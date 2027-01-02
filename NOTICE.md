# Whose work is used

Freefall is its owner's own program, under the licence in `LICENSE`. These parts come from others. Where a part is under Apache-2.0, its text is in
`licenses/Apache-2.0.txt`.

- **The voices**: [Pocket TTS Turkish](https://huggingface.co/wite-tech/pocket-tts-turkish) by wite-tech, based on
  [Pocket TTS](https://huggingface.co/kyutai/pocket-tts) by Kyutai, both CC-BY-4.0. `tools/voice.sh` turns the weights into
  8 bits and leaves out the part that listens to new voices. Its five voices are synthetic and nobody's recording.
- **The voice "Ema"**: [EMA Lightning](https://huggingface.co/canberkkkkkk/ema-lightning) 1.1.2 by Canberk Aslan, Apache-2.0. `voice/src/ema.rs`,
  parts of `voice/src/text.rs` and `tools/unpack-ema.py` are its published program written anew in Rust and Python, changed for one phone.
- **The network that runs them**: [xn-ptts](https://github.com/gradium-ai/xn-ptts) by Gradium, MIT or Apache-2.0, through the
  [fork](https://github.com/gabrieldemarmiesse/xn-ptts) Kyutai's pocket-tts uses. How it is driven in `voice/src/pocket.rs`
  follows Kyutai's [pocket-tts](https://github.com/kyutai-labs/pocket-tts), MIT. The rules in `voice/src/text.rs` come from
  [pocket-tts-turkish](https://github.com/witetech/pocket-tts-turkish), Apache-2.0.
- **The way to the phone**: [idevice](https://github.com/jkcoxson/idevice) and [jktcp](https://github.com/jkcoxson/jktcp) by
  Jackson Coxson, MIT. jktcp lies in `mac/vendor/jktcp`, changed so that a port that keeps silent holds up nobody
  else, the phone may send large pieces, and a busy line sends nothing twice.
- **The signs**: [Phosphor Icons](https://github.com/phosphor-icons/core), MIT, and [Lucide](https://github.com/lucide-icons/lucide),
  ISC, redrawn in nine weights by `tools/looks/glyphs.py`. Their licences are in `ios/Looks/Sources/Looks/NOTICE.md`.
- **The letters**: Google Sans Flex, Unbounded, Big Shoulders, Oxanium, Fraunces, Doto and Bricolage Grotesque from
  [Google Fonts](https://github.com/google/fonts), all under the SIL Open Font License, cut and renamed by
  `tools/looks/fonts.py`. Their licences lie next to them in `ios/Looks/Fonts`.
- **What others found out about iOS**: in which form it takes a home screen, by
  [homescreen-mcp](https://github.com/Justin1491/homescreen-mcp), MIT; which key opens the app switcher, by
  [ipb](https://github.com/ipbtools/ipb); how a finger comes in from the edge of the screen, by
  [go-ios](https://github.com/danielpaulus/go-ios), MIT, and [pymobiledevice3](https://github.com/doronz88/pymobiledevice3).
  None of their code is in here. How a hand is turned in the Dynamic Island comes from
  [ClockHandKit](https://github.com/giljihun/ClockHandKit), MIT, copyright (c) 2026 GIL, and [omi](https://github.com/BasedHardware/omi).
- **How a chat is measured and moves**: sizes, distances and times from the iPhone app of [T3 Code](https://github.com/pingdotgg/t3code), MIT, copyright (c) 2026 T3 Tools Inc.
  How an answer appears word by word (`ios/Looks/Sources/Looks/Chats/Page/StreamPacer.swift`) is the `StreamingPacer` of
  [react-native-enriched-markdown](https://github.com/software-mansion/enriched-markdown), MIT, copyright (c) 2025 Software Mansion, written anew in Swift.
- **Apple's developer image**: what lies in `mac/src/image` is Apple's, taken from Xcode. The image itself is not in here; the phone fetches it from
  [DeveloperDiskImage](https://github.com/doronz88/DeveloperDiskImage).
- **The names in the tests**: common first names from
  [popular-names-by-country-dataset](https://github.com/sigpwned/popular-names-by-country-dataset), CC0.
