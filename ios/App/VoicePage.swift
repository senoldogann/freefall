import Looks
import SwiftUI

/// Fills the page "Ses" of the package with the voices on this phone.
struct VoicePage: View {
    let assistant: Assistant
    @AppStorage(Voice.key) private var chosen = Voice.chosen
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    /// Nil until he has turned it: then VoiceOver decides.
    @AppStorage(Mouth.saysStepsKey) private var saysSteps: Bool?
    @AppStorage(Assistant.listensOnKey) private var listensOn = true
    @AppStorage(Assistant.hearsPhraseKey) private var hearsPhrase = true
    /// The one that is saying who it is.
    @State private var speaking: Voice?

    var body: some View {
        VoiceScreen(
            state: VoiceState(isLoud: isLoud, saysSteps: saysSteps ?? Mouth.saysSteps, listensOn: listensOn, hearsPhrase: hearsPhrase, voices: Voice.all.map(\.entry), chosen: chosen.entry, speaking: speaking?.rawValue, isBusy: assistant.phase.isBusy),
            actions: VoiceActions(
                setLoud: { isLoud = $0 }, setSaysSteps: { saysSteps = $0 }, setListensOn: { listensOn = $0 }, setHearsPhrase: { hearsPhrase = $0 }, choose: choose, listen: { speaking = Voice(rawValue: $0.id) }, hush: hush
            )
        )
        // begins anew with another voice
        .task(id: speaking) {
            guard let speaking else { return }
            await assistant.introduce(speaking)
            if !Task.isCancelled { self.speaking = nil }
        }
        .onDisappear(perform: hush)
    }

    /// Whoever chooses a voice hears it, too.
    private func choose(_ entry: VoiceEntry) {
        guard let voice = Voice(rawValue: entry.id) else { return }
        chosen = voice
        speaking = voice
    }

    private func hush() {
        guard speaking != nil else { return }
        speaking = nil
        assistant.stopIntroducing()
    }
}

private extension Voice {
    var entry: VoiceEntry { VoiceEntry(id: rawValue, name: name, character: character) }
}
