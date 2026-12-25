# Whose work is used

Freefall is its owner's own program. These parts come from others.

- **The voices**: [Pocket TTS Turkish](https://huggingface.co/wite-tech/pocket-tts-turkish) by wite-tech, based on
  [Pocket TTS](https://huggingface.co/kyutai/pocket-tts) by Kyutai, both CC-BY-4.0. `tools/voice.sh` turns the weights into
  8 bits and leaves out the part that listens to new voices. The five voices are synthetic and nobody's recording.
- **The network that runs them**: [xn-ptts](https://github.com/gradium-ai/xn-ptts) by Gradium, MIT or Apache-2.0, through the
  [fork](https://github.com/gabrieldemarmiesse/xn-ptts) Kyutai's pocket-tts uses. How it is driven in `voice/src/speaker.rs`
  follows Kyutai's [pocket-tts](https://github.com/kyutai-labs/pocket-tts), MIT. The rules in `voice/src/text.rs` come from
  [pocket-tts-turkish](https://github.com/witetech/pocket-tts-turkish), Apache-2.0.
- **The way to the phone**: [idevice](https://github.com/jkcoxson/idevice) by Jackson Coxson, MIT.
