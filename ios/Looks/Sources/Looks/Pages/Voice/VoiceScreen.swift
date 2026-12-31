import SwiftUI

/// The page "Ses": whether results are said at all and by whom, and when it listens by itself.
public struct VoiceScreen: View {
    private let state: VoiceState
    private let actions: VoiceActions

    public init(state: VoiceState, actions: VoiceActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        PageScreen(localized("Ses")) {
            PageGroup(nil, note: state.isLoud ? nil : localized("Kapalıyken konuşmam, sonucu yalnızca yazarım.")) {
                SwitchRow(RowLabel(localized("Sonucu sesli söyle")), isOn: Binding { state.isLoud } set: { actions.setLoud($0) })
                // without the voice there is nothing to say them with
                if state.isLoud { SwitchRow(RowLabel(localized("Her adımı söyle")), isOn: Binding { state.saysSteps } set: { actions.setSaysSteps($0) }) }
            }
            PageGroup(localized("Ne zaman dinleyeyim"), note: state.listeningNote) {
                SwitchRow(RowLabel(localized("Seslendiğinde")), isOn: Binding { state.hearsPhrase } set: { actions.setHearsPhrase($0) })
                SwitchRow(RowLabel(localized("Cevaptan sonra 30 saniye")), isOn: Binding { state.listensOn } set: { actions.setListensOn($0) })
            }
            if let problem = state.problem { PageGroup { StatusLine(.warning, problem, tone: .urgent) } }
            PageGroup(localized("Kimin sesiyle"), note: state.note) {
                ForEach(state.voices) { voice in
                    VoiceRow(voice: voice, isChosen: voice.id == state.chosen.id, isSpeaking: voice.id == state.speaking, isBusy: state.isBusy, actions: actions)
                }
            }
        }
    }
}

/// A button that lets the voice be heard, and beside it the row that chooses it.
private struct VoiceRow: View {
    let voice: VoiceEntry
    let isChosen: Bool
    let isSpeaking: Bool
    let isBusy: Bool
    let actions: VoiceActions
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 0) {
            Button { if isSpeaking { actions.hush() } else { actions.listen(voice) } } label: {
                Sign(isSpeaking ? .stop : .play)
                    .typeset(\.body)
                    .dynamicTypeSize(...DynamicTypeSize.xxLarge)
                    .foregroundStyle(isSpeaking ? .onDeep : .ink)
                    .frame(width: 40, height: 40)
                    .background(isSpeaking ? .deep : .quiet, in: look.corners[\.button])
                    .padding(.leading, PageMetrics.inset)
                    .frame(maxHeight: .infinity)
                    .frame(minHeight: 60)
            }
            .buttonStyle(RowStyle())
            .disabled(isBusy)
            .accessibilityLabel(isSpeaking ? localized("\(voice.name), sustur") : localized("\(voice.name), dinle"))
            Button { actions.choose(voice) } label: {
                RowFrame { RowFace(RowLabel(voice.name).detail(voice.character)) } end: { Sign(.check).foregroundStyle(.signalText).opacity(isChosen ? 1 : 0) }
                    .frame(maxHeight: .infinity)
            }
            .buttonStyle(RowStyle())
            .accessibilityAddTraits(isChosen ? .isSelected : [])
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}
