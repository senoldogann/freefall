//! Says a text on the Mac, writes it to a file and tells how long everything took.
//! usage: try <folder> <cores> <voice> <text> <file.wav>

use std::error::Error;
use std::path::Path;
use std::time::Instant;

use freefall_voice::speaker::{RATE, Speaker};

fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| ((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    file
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [folder, cores, voice, text, file] = arguments.as_slice() else { return Err("usage: try <folder> <cores> <voice> <text> <file.wav>".into()) };
    let start = Instant::now();
    let speaker = Speaker::open(Path::new(folder), cores.parse()?)?;
    let opened = start.elapsed();
    let start = Instant::now();
    let (mut sound, mut first, mut audible) = (Vec::new(), None, None);
    speaker.say(voice, text, &mut |part| {
        first.get_or_insert_with(|| start.elapsed());
        if let Some(at) = part.iter().position(|sample| sample.abs() > 0.02) {
            audible.get_or_insert(sound.len() + at);
        }
        sound.extend_from_slice(part);
        true
    })?;
    let all = start.elapsed();
    let seconds = sound.len() as f64 / RATE as f64;
    println!(
        "opened in {:.0} ms, first sound after {:.0} ms, {:.0} ms of silence before the first word, {seconds:.2} s of sound in {:.0} ms ({:.1} times as fast)",
        opened.as_secs_f64() * 1e3,
        first.unwrap_or_default().as_secs_f64() * 1e3,
        audible.unwrap_or(0) as f64 / RATE as f64 * 1e3,
        all.as_secs_f64() * 1e3,
        seconds / all.as_secs_f64()
    );
    std::fs::write(file, wav(&sound))?;
    Ok(())
}
