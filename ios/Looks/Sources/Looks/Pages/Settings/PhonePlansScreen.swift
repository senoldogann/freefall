import SwiftUI

/// The page "Planlananlar" of a phone that works alone: what can be started now, what comes later, and what still waits at the Mac. Whoever removes one is asked by the app,
/// which also has the button that starts editing.
public struct PhonePlansScreen: View {
    private let state: PhonePlansState
    private let isEditing: Bool
    private let actions: PhonePlansActions

    public init(state: PhonePlansState, isEditing: Bool, actions: PhonePlansActions) {
        self.state = state
        self.isEditing = isEditing
        self.actions = actions
    }

    private var listed: [PhonePlan] { state.listed(isEditing: isEditing) }

    public var body: some View {
        PageScreen(localized("Planlananlar")) {
            if !state.canTell {
                PageGroup {
                    HeroRow(.warning, title: localized("Haber veremiyorum"), detail: localized("Bildirimlerim kapalı. Zamanı gelen planı yalnızca burada görürsün."), tone: .urgent)
                    ButtonRow(RowLabel(localized("Bildirimlere izin ver")), action: actions.allow)
                }
            }
            if !state.due.isEmpty {
                PageGroup(localized("Zamanı geldi")) {
                    ForEach(state.due) { one in
                        ButtonRow(RowLabel(one.plan.task).detail(localized("En geç \(one.until)")).action(localized("Başlat"))) { actions.start(one) }
                    }
                }
            }
            if !state.troubles.isEmpty {
                PageGroup(localized("Bakman gerekenler")) {
                    ForEach(state.troubles) { one in ValueRow(RowLabel(one.task).wrong(one.text)) }
                }
            }
            if state.isEmpty {
                PageGroup { HeroRow(.calendar, title: localized("Plan yok"), detail: localized("“Her sabah 8'de hava durumunu söyle” diyerek ekleyebilirsin."), tone: .calm) }
            }
            if !listed.isEmpty {
                PageGroup(localized("Planların"), note: state.note) {
                    ForEach(listed) { plan in
                        RemovableRow(RowLabel(plan.task).detail(plan.when), isEditing: isEditing) { actions.remove(plan) }
                    }
                }
            }
            if !state.atTheMac.isEmpty {
                PageGroup(localized("Şimdilik çalışmayanlar"), note: localized("Bunlar Mac'inde kayıtlı. “Mac olmadan çalış”ı kapatınca yeniden çalışırlar.")) {
                    ForEach(state.atTheMac) { one in ValueRow(RowLabel(one.title).detail(one.detail)) }
                }
            }
        }
    }
}

/// What the owner can do there.
@MainActor
public struct PhonePlansActions {
    let start: (DuePlan) -> Void
    let remove: (PhonePlan) -> Void
    /// Asks iOS, or leads to the settings if he has said no before.
    let allow: () -> Void

    public init(start: @escaping (DuePlan) -> Void, remove: @escaping (PhonePlan) -> Void, allow: @escaping () -> Void) {
        self.start = start
        self.remove = remove
        self.allow = allow
    }

    /// For a picture, which nobody can press.
    public static let none = PhonePlansActions(start: { _ in }, remove: { _ in }, allow: {})
}
