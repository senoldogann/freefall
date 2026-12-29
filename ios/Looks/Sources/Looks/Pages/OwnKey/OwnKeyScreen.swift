import SwiftUI

/// The page "Kendi anahtarın": a key of the owner's own, so that the phone thinks by itself, what it may cost, and what is
/// wrong when it does not. The large button is always the next step. Removing the key is asked about by the app, with an alert.
public struct OwnKeyScreen: View {
    private let state: OwnKeyState
    /// The key while it is typed. It is never kept here, and never shown again.
    @Binding private var key: String
    private let actions: OwnKeyActions

    public init(state: OwnKeyState, key: Binding<String>, actions: OwnKeyActions) {
        self.state = state
        _key = key
        self.actions = actions
    }

    public var body: some View {
        PageScreen(localized("Kendi anahtarın")) {
            if state.hasKey { standing } else { why }
            who
            if !state.hasKey, let trouble = state.troubleWords { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            if !state.hasKey { keyToGive }
            if !state.hasKey, !state.isBusy { MainButton(localized("Kontrol et ve kaydet"), action: actions.keepKey).disabled(key.isEmpty) }
            limits
            PageGroup(localized("Bilmen gerekenler")) { ForEach(state.facts) { StatusLine($0.glyph, $0.text, tone: .calm) } }
            if state.hasKey { keptKey }
        }
    }

    /// What the key is for and what it costs, while there is none.
    private var why: some View {
        PageGroup {
            StatusLine(.phone, state.promise, tone: .calm)
            StatusLine(.bolt, state.cost, tone: .calm)
        }
    }

    private var who: some View {
        PageGroup(localized("Kim düşünsün"), note: state.effortNote) {
            PickRow(RowLabel(localized("Sağlayıcı")), options: state.houses, choice: Binding { state.house } set: { actions.choose($0) }) { $0.name }
            if state.hasKey { LinkRow(RowLabel(localized("Model")).value(state.model?.name ?? localized("Seç")), to: ModelsPlace()) }
            if state.hasKey, !state.efforts.isEmpty {
                PickRow(RowLabel(localized("Düşünme")), options: state.effortsToChoose, choice: Binding { state.effort } set: { actions.setEffort($0) }) { OwnKeyState.name(of: $0) }
            }
        }
        .disabled(state.isBusy)
    }

    private var keyToGive: some View {
        PageGroup(localized("Anahtar"), note: state.keyPlace) {
            if state.isBusy {
                WaitingRow(RowLabel(localized("Anahtarı kontrol ediyorum")))
            } else {
                SecretRow(localized("API anahtarı"), text: $key)
                ButtonRow(RowLabel(localized("Anahtar al")).detail(state.consoleLine), action: actions.openConsole)
            }
        }
    }

    /// Whether it works, what today has cost, and what is wrong if it does not.
    private var standing: some View {
        PageGroup {
            HeroRow(state.isWorking ? .check : .warning, title: state.standing, detail: state.usedWords, tone: state.trouble == nil ? .calm : .urgent)
            if let trouble = state.troubleWords { StatusLine(.warning, trouble, tone: .urgent) }
        }
    }

    private var limits: some View {
        PageGroup(localized("Sınırlar"), note: state.limitsNote) {
            PickRow(RowLabel(localized("Bir istekte en çok")), options: OwnKeyLimits.request, choice: Binding { state.requestLimit } set: { actions.setRequestLimit($0) }) {
                OwnKeyState.money($0)
            }
            PickRow(RowLabel(localized("Bir günde en çok")), options: OwnKeyLimits.day, choice: Binding { state.dayLimit } set: { actions.setDayLimit($0) }) {
                OwnKeyState.money($0)
            }
        }
        .disabled(state.isBusy)
    }

    private var keptKey: some View {
        PageGroup(localized("Anahtar"), note: state.keyPlace) {
            ValueRow(RowLabel(localized("API anahtarı")).sign(.key).value(localized("Var")))
            DangerRow(localized("Anahtarı sil"), action: actions.dropKey).disabled(state.isBusy)
        }
    }
}
