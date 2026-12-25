import Looks
import SwiftUI

/// The voices on this phone. A tap chooses one and lets it introduce itself.
struct VoicePage: View {
    let assistant: Assistant
    @AppStorage(Voice.key) private var chosen = Voice.chosen

    var body: some View {
        Page {
            Section {
                ForEach(Voice.all) { voice in
                    Button { choose(voice) } label: {
                        LabeledContent {
                            Sign(.check).foregroundStyle(.signalText).opacity(voice == chosen ? 1 : 0)
                        } label: {
                            Text(voice.name)
                            Text(voice.character).typeset(\.detail).foregroundStyle(.soft)
                        }
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(voice == chosen ? .isSelected : [])
                }
            } footer: {
                Footer("Sesler telefonun içinde üretilir; söylediklerim hiçbir yere gönderilmez. Dinlemek için birine dokun.")
            }
        }
        .navigationTitle("Ses")
    }

    private func choose(_ voice: Voice) {
        chosen = voice
        assistant.introduce(voice)
    }
}
