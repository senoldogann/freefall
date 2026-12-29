import SwiftUI

/// The page "Alarmlar". Whoever removes one is asked by the app, which also has the button that starts editing.
public struct AlarmsScreen: View {
    private let alarms: AlarmListing<ForLater>
    private let isEditing: Bool
    private let remove: (ForLater) -> Void

    public init(alarms: AlarmListing<ForLater>, isEditing: Bool, remove: @escaping (ForLater) -> Void) {
        self.alarms = alarms
        self.isEditing = isEditing
        self.remove = remove
    }

    public var body: some View {
        PageScreen(localized("Alarmlar")) {
            switch alarms {
            case .loading:
                PageGroup { StatusLine(.alarm, localized("Alarmlar okunuyor."), tone: .calm) }
            case .unavailable:
                PageGroup { HeroRow(.warning, title: localized("Alarmlar okunamadı"), detail: localized("iOS listeyi şu an vermiyor. Biraz sonra bir daha bak."), tone: .urgent) }
            case let .listed(rows) where rows.isEmpty:
                PageGroup { HeroRow(.alarm, title: localized("Alarm yok"), detail: localized("“Yarın yediye alarm kur” de, kurayım."), tone: .calm) }
            case let .listed(rows):
                PageGroup(nil, note: localized("Bunları ben kurdum, Saat uygulaması göstermez. “14.00 alarmını sil” demen de yeter.")) {
                    ForEach(rows) { one in RemovableRow(RowLabel(one.title).detail(one.detail), isEditing: isEditing) { remove(one) } }
                }
            }
        }
    }
}

/// The page "Planlananlar". Whoever removes one is asked by the app, which also has the button that starts editing.
public struct PlansScreen: View {
    private let plans: PlanListing
    private let removal: PlanRemovalNote?
    private let isMacThere: Bool
    /// He wants no Mac, and only that one does what is planned.
    private let isAlone: Bool
    private let isEditing: Bool
    private let remove: (ForLater) -> Void

    public init(plans: PlanListing, removal: PlanRemovalNote?, isMacThere: Bool, isAlone: Bool, isEditing: Bool, remove: @escaping (ForLater) -> Void) {
        self.plans = plans
        self.removal = removal
        self.isMacThere = isMacThere
        self.isAlone = isAlone
        self.isEditing = isEditing
        self.remove = remove
    }

    public var body: some View {
        PageScreen(localized("Planlananlar")) {
            if let notice { PageGroup { notice } }
            if let removal { PageGroup { StatusLine(.calendar, removal.text, tone: removal == .waiting ? .calm : .urgent) } }
            if !plans.rows.isEmpty {
                PageGroup {
                    ForEach(plans.rows) { one in
                        let label = RowLabel(one.title).detail(one.detail)
                        // a removable row can also be swiped away, held, and removed by VoiceOver
                        if plans.canRemove(after: removal) { RemovableRow(label, isEditing: isEditing) { remove(one) } } else { ValueRow(label) }
                    }
                }
            }
        }
    }

    /// What there is to say about the list itself. Of one that is current and has something in it, nothing.
    private var notice: HeroRow? {
        if isAlone { return HeroRow(.warning, title: localized("Planlar şimdilik çalışmaz"), detail: localized("Mac'inde bekliyorlar. “Mac olmadan çalış”ı kapatınca yeniden çalışırlar."), tone: .urgent) }
        return switch plans {
        case let .current(rows): rows.isEmpty ? HeroRow(.calendar, title: localized("Plan yok"), detail: localized("“Her sabah 8'de hava durumunu söyle” de, yapayım."), tone: .calm) : nil
        case .unseen, .saved: isMacThere ? HeroRow(.calendar, title: localized("Planlar geliyor"), detail: localized("Mac'in listeyi birazdan gönderir."), tone: .calm) : HeroRow(.warning, title: localized("Mac'ine bağlı değil"), detail: whileAway, tone: .urgent)
        }
    }

    private var whileAway: String {
        switch plans {
        case let .saved(rows) where rows.isEmpty: localized("Son baktığımda plan yoktu. Bağlanınca burada görürsün.")
        case .saved: localized("Bunlar son bildiklerim. Bağlanınca silebilirsin.")
        case .unseen, .current: localized("Planlar Mac'inde durur. Bağlanınca burada görürsün.")
        }
    }
}
