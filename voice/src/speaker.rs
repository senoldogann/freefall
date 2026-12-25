//! The network: text in, sound out, 80 ms at a time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ptts::flow_lm::{FlowLMState, NormalRng, StepInput};
use ptts::transformer::{LayerAttentionState, StreamingMHAState, StreamingTransformerState};
use ptts::tts_model::{TTSConfig, TTSModel, TTSState};
use safetensors::SafeTensors;
use xn::quantized::Q80F32;
use xn::{CPU, CpuDevice, Tensor};

use crate::pieces::Pieces;
use crate::text;

/// Samples in a second.
pub const RATE: usize = 24_000;
/// The files the folder of a voice holds.
pub const WEIGHTS: &str = "model.gguf";
pub const PIECES: &str = "pieces.json";
pub const VOICES: &str = "voices";

const FRAMES_A_SECOND: f32 = 12.5;
/// Samples in a frame.
const DECODED: usize = RATE * 80 / 1000;
/// How freely it speaks; the value the weights were published with.
const TEMPERATURE: f32 = 0.3;
/// The same words always sound the same. Of six seeds none was understood better than this one.
const SEED: u64 = 42;
/// The network sometimes wants to stop before it has begun.
const FEWEST_FRAMES: usize = 6;
const PAUSE_BETWEEN_SENTENCES: usize = RATE * 150 / 1000;
/// A sentence begins with a small click, which 5 ms of fading in hide.
const FADE: usize = RATE / 200;
/// The network breathes in for up to a fifth of a second before the first word. Nobody has to wait for that. How loud 20 ms
/// are tells breath and noise (0.001 to 0.003) from a word; a soft F or S comes just before that.
const BLOCK: usize = RATE / 50;
const VOICE: f32 = 0.004;
const BEFORE_THE_FIRST_WORD: usize = 2 * BLOCK;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("cannot read {path}: {source}")]
    File { path: PathBuf, source: std::io::Error },
    #[error("{path} is not what it should be: {reason}")]
    Damaged { path: PathBuf, reason: String },
    #[error("there is no voice called {0}")]
    NoSuchVoice(String),
    #[error("the network failed: {0}")]
    Network(#[from] xn::Error),
}

/// What the network remembers after it has heard a voice; every sentence begins there.
type Memory = StreamingTransformerState<f32, CpuDevice>;

pub struct Speaker {
    network: TTSModel<Q80F32>,
    pieces: Arc<Pieces>,
    voices: HashMap<String, Memory>,
}

struct Shared(Arc<Pieces>);

impl ptts::Tokenizer for Shared {
    fn encode(&self, text: &str) -> xn::Result<Vec<u32>> {
        Ok(self.0.cut(text))
    }

    fn decode(&self, _: &[u32]) -> xn::Result<String> {
        Err(xn::Error::msg("pieces are never read back"))
    }
}

pub fn network() -> Result<TTSConfig, VoiceError> {
    serde_json::from_str(include_str!("../model.json")).map_err(|error| VoiceError::Damaged { path: "model.json".into(), reason: error.to_string() })
}

fn read(path: &Path) -> Result<Vec<u8>, VoiceError> {
    std::fs::read(path).map_err(|source| VoiceError::File { path: path.into(), source })
}

impl Speaker {
    /// Reads the folder `pack` made, on as many processor cores as it is given.
    pub fn open(folder: &Path, cores: usize) -> Result<Self, VoiceError> {
        xn::set_num_threads(cores);
        let path = folder.join(PIECES);
        let list: Vec<String> = serde_json::from_slice(&read(&path)?).map_err(|error| VoiceError::Damaged { path, reason: error.to_string() })?;
        let pieces = Arc::new(Pieces::new(list));
        let weights = ptts::loader::load_weights::<Q80F32>(&folder.join(WEIGHTS), &CPU).map_err(|error| VoiceError::Damaged { path: folder.join(WEIGHTS), reason: error.to_string() })?;
        let network = TTSModel::load(&weights, Box::new(Shared(pieces.clone())), &network()?, &HashMap::new())?;
        let folder = folder.join(VOICES);
        let files = std::fs::read_dir(&folder).map_err(|source| VoiceError::File { path: folder.clone(), source })?;
        let mut voices = HashMap::new();
        for path in files.filter_map(|file| Some(file.ok()?.path())).filter(|path| path.extension().is_some_and(|kind| kind == "safetensors")) {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            voices.insert(name, memory(&path)?);
        }
        Ok(Self { network, pieces, voices })
    }

    pub fn voices(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.voices.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Says a text and hands over every piece of sound as soon as it is there, until `take` answers that it is enough.
    pub fn say(&self, voice: &str, text: &str, take: &mut dyn FnMut(&[f32]) -> bool) -> Result<(), VoiceError> {
        let memory = self.voices.get(voice).ok_or_else(|| VoiceError::NoSuchVoice(voice.into()))?;
        for (at, sentence) in text::sentences(text, &self.pieces).iter().enumerate() {
            if at > 0 && !take(&[0.0; PAUSE_BETWEEN_SENTENCES]) || !self.say_sentence(memory, sentence, take)? {
                break;
            }
        }
        Ok(())
    }

    fn say_sentence(&self, memory: &Memory, sentence: &str, take: &mut dyn FnMut(&[f32]) -> bool) -> Result<bool, VoiceError> {
        let pieces = self.pieces.cut(sentence);
        let most_frames = ((pieces.len() as f32 / 3.0 + 2.0) * FRAMES_A_SECOND).ceil() as usize;
        let heard = memory.layer_states.first().map_or(0, |layer| if let LayerAttentionState::FlowLm(state) = layer { state.current_end } else { 0 });
        let transformer_state = memory.with_seq_budget(heard + pieces.len() + most_frames)?;
        let mut state = TTSState { flow_lm_state: FlowLMState { transformer_state, conditions: None } };
        self.network.prompt_text(&mut state, &pieces)?;
        let mut decoder = self.network.init_mimi_state(1)?;
        let mut chance = NormalRng::new(TEMPERATURE, SEED)?;
        // a short answer needs a little longer to fade away
        let after_the_end = if sentence.split_whitespace().count() <= 4 { 5 } else { 3 };
        let (mut last, mut end) = (None, None);
        // the end of what was not worth hearing, until the first word comes
        let mut before = Some(Vec::new());
        for frame in 0..most_frames {
            let input = last.as_ref().map_or(StepInput::Bos { batch: 1 }, StepInput::Latent);
            let (latent, is_end) = self.network.generate_step(&mut state, input, &mut chance)?;
            if is_end && end.is_none() && frame >= FEWEST_FRAMES {
                end = Some(frame);
            }
            let mut sound = self.network.decode_latent(&latent, &mut decoder)?.to_vec()?;
            last = Some(latent);
            let word = sound.chunks(BLOCK).position(is_voice);
            if end.is_some_and(|end| word.is_none() || frame >= end + after_the_end) {
                break;
            }
            if let Some(silence) = &mut before {
                silence.append(&mut sound);
                let keep = word.map_or(BEFORE_THE_FIRST_WORD, |word| BEFORE_THE_FIRST_WORD + DECODED - word * BLOCK);
                silence.drain(..silence.len().saturating_sub(keep));
                if word.is_none() {
                    continue;
                }
                silence.iter_mut().take(FADE).enumerate().for_each(|(at, sample)| *sample *= at as f32 / FADE as f32);
                sound = before.take().unwrap_or_default();
            }
            if !take(&sound) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn is_voice(block: &[f32]) -> bool {
    block.iter().map(|sample| sample * sample).sum::<f32>() > VOICE * VOICE * block.len() as f32
}

/// Reads what `pack` saved after the network had heard a voice.
fn memory(path: &Path) -> Result<Memory, VoiceError> {
    let damaged = |reason: String| VoiceError::Damaged { path: path.into(), reason };
    let bytes = read(path)?;
    let file = SafeTensors::deserialize(&bytes).map_err(|error| damaged(error.to_string()))?;
    let mut layer_states = Vec::new();
    while let Ok(cache) = file.tensor(&format!("layer.{}", layer_states.len())) {
        let [2, 1, heard, heads, width] = *cache.shape() else { return Err(damaged(format!("a layer of shape {:?}", cache.shape()))) };
        let numbers: Vec<f32> = cache.data().as_chunks::<4>().0.iter().map(|bytes| f32::from_le_bytes(*bytes)).collect();
        let (keys, values) = numbers.split_at(numbers.len() / 2);
        let tensor = |numbers: &[f32]| Tensor::from_vec(numbers.to_vec(), (1, heard, heads, width), &CPU);
        layer_states.push(LayerAttentionState::FlowLm(StreamingMHAState { k_cache: tensor(keys)?, v_cache: tensor(values)?, current_end: heard }));
    }
    if layer_states.is_empty() { Err(damaged("no layers".into())) } else { Ok(StreamingTransformerState { layer_states }) }
}
