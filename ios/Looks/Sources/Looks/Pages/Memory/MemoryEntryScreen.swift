import SwiftUI

/// One thing that is remembered, and all the owner can do about it. The button that saves a new wording is added by the app.
public struct MemoryEntryScreen: View {
    private let entry: MemoryEntry
    @Binding private var text: String
    private let standing: MemoryStanding
    private let actions: MemoryActions

    /// The text is what the owner makes of the sentence.
    public init(entry: MemoryEntry, text: Binding<String>, standing: MemoryStanding, actions: MemoryActions) {
        self.entry = entry
        _text = text
        self.standing = standing
        self.actions = actions
    }

    public var body: some View {
        PageScreen(entry.kind.single) {
            switch standing {
            case .there: EmptyView()
            case .macAway: PageGroup { StatusLine(.warning, localized("Mac'ine bağlanınca değiştirebilirsin."), tone: .urgent) }
            case .gone: PageGroup { StatusLine(.warning, text == entry.text ? localized("Bu kayıt artık yok.") : localized("Bu kayıt artık yok. Yazdığın kaydedilmedi."), tone: .urgent) }
            }
            if entry.isLocked != nil, standing == .there {
                PageGroup(localized("Yanlışsa dokunup düzelt")) {
                    // a field breaks words that are too long for it, and does not become smaller for them by itself
                    FieldRow(localized("Bilgi"), text: $text).typeset(\.body).dynamicTypeSize(...DynamicTypeSize.accessibility3)
                }
            } else if standing == .gone, text != entry.text {
                // so that he can take it along
                PageGroup(localized("Yazdığın")) { ValueRow(RowLabel(text)).textSelection(.enabled) }
            } else {
                PageGroup(standing == .gone ? localized("Son bildiğim") : localized("Bildiğim")) { ValueRow(RowLabel(entry.text)) }
            }
            PageGroup(localized("Nereden biliyorum")) { ValueRow(RowLabel(entry.reason)) }
            if let isLocked = entry.isLocked {
                PageGroup(nil, note: localized("Kilitliyken konuşarak değişmez, yalnızca buradan değişir.")) {
                    SwitchRow(RowLabel(localized("Kilitli")).sign(.lock), isOn: Binding { isLocked } set: { actions.setLocked(entry, $0) })
                }
                .disabled(standing != .there)
            }
            PageGroup(nil, note: entry.kind == .habit ? localized("Unutursam bir dahaki sefere baştan düşünürüm.") : nil) {
                DangerRow(localized("Bunu unut")) { actions.forget(entry) }
            }
            .disabled(standing != .there)
        }
    }
}

/// The page before everything is forgotten: what goes, and that it does not come back. The app asks once more.
public struct ForgettingScreen: View {
    private let state: MemoryState
    private let forget: () -> Void

    public init(state: MemoryState, forget: @escaping () -> Void) {
        self.state = state
        self.forget = forget
    }

    public var body: some View {
        let count = { (kinds: Set<MemoryKind>) in "\(state.entries.count { kinds.contains($0.kind) })" }
        PageScreen(localized("Hepsini unut")) {
            PageGroup {
                HeroRow(.warning, title: localized("Geri alınamaz"), detail: localized("Kilitlediklerin de silinir."), tone: .urgent)
            }
            PageGroup(localized("Silinecekler")) {
                ValueRow(RowLabel(localized("Hakkında bildiklerim")).sign(.person).value(count([.person, .app, .wish, .over])))
                ValueRow(RowLabel(localized("Öğrendiğim işler")).sign(.bolt).value(count([.habit])))
                ValueRow(RowLabel(localized("Telefonu kullanışın")).sign(.phone).value(count([.usage])))
                ValueRow(RowLabel(localized("Kayıtlı yerlerin")).sign(.place).value("\(state.places.count)"))
                ValueRow(RowLabel(localized("Geçmiş")).sign(.history).value(localized("Tümü")))
            }
            PageGroup(nil, note: state.isMacThere ? nil : localized("Mac'ine bağlanınca silebilirsin.")) {
                DangerRow(localized("Hepsini unut"), action: forget)
            }
            .disabled(!state.isMacThere || state.isEmpty)
        }
    }
}
