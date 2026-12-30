import Looks
import SwiftUI

/// The page "Ses" in every state worth a look. All names and texts are made up.
@MainActor
enum VoiceSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            sample("voice", VoiceState(isLoud: true, saysSteps: true, listensOn: true, hearsPhrase: true, voices: voices, chosen: ela, speaking: nil, isBusy: false)),
            sample("voice-speaking", VoiceState(isLoud: true, saysSteps: true, listensOn: true, hearsPhrase: true, voices: voices, chosen: ela, speaking: "kaan", isBusy: false)),
            sample("voice-silent", VoiceState(isLoud: false, saysSteps: false, listensOn: false, hearsPhrase: false, voices: voices, chosen: ela, speaking: nil, isBusy: true)),
            sample("voice-gone", VoiceState(isLoud: true, saysSteps: true, listensOn: true, hearsPhrase: true, voices: [yelda], chosen: ela, speaking: nil, isBusy: false)),
        ]
    }

    private static func sample(_ name: String, _ state: VoiceState) -> PageSample {
        PageSample(name, bar: .back) { VoiceScreen(state: state, actions: .none) }
    }

    private static let ela = VoiceEntry(id: "ela", name: "Ela", character: "Sıcak ve dostça")
    private static let yelda = VoiceEntry(id: "yelda", name: "Yelda", character: "iPhone'un kendi sesi")
    private static let voices = [
        ela,
        VoiceEntry(id: "defne", name: "Defne", character: "Parlak ve enerjik"),
        VoiceEntry(id: "lale", name: "Lale", character: "Özgüvenli ve net"),
        VoiceEntry(id: "mert", name: "Mert", character: "Genç ve enerjik"),
        VoiceEntry(id: "kaan", name: "Kaan", character: "Tok ve kararlı"),
        VoiceEntry(id: "ema", name: "Ema", character: "Doğal ve akıcı"),
        yelda,
    ]
}
