import SwiftUI

/// The page "Alarmlar". Whoever removes one is asked by the app, which also has the button that starts editing.
public struct AlarmsScreen: View {
    private let alarms: [ForLater]
    private let isEditing: Bool
    private let remove: (ForLater) -> Void

    public init(alarms: [ForLater], isEditing: Bool, remove: @escaping (ForLater) -> Void) {
        self.alarms = alarms
        self.isEditing = isEditing
        self.remove = remove
    }

    public var body: some View {
        PageScreen("Alarmlar") {
            if alarms.isEmpty {
                PageGroup { HeroRow(.alarm, title: "Alarm yok", detail: "“Yarın yediye alarm kur” de, kurayım.", tone: .calm) }
            } else {
                PageGroup(nil, note: "Bunları ben kurdum, Saat uygulaması göstermez. “14.00 alarmını sil” demen de yeter.") {
                    ForEach(alarms) { one in RemovableRow(RowLabel(one.title).detail(one.detail), isEditing: isEditing) { remove(one) } }
                }
            }
        }
    }
}

/// The page "Planlananlar". Whoever removes one is asked by the app, which also has the button that starts editing.
public struct PlansScreen: View {
    private let plans: [ForLater]
    private let isEditing: Bool
    private let remove: (ForLater) -> Void

    public init(plans: [ForLater], isEditing: Bool, remove: @escaping (ForLater) -> Void) {
        self.plans = plans
        self.isEditing = isEditing
        self.remove = remove
    }

    public var body: some View {
        PageScreen("Planlananlar") {
            if plans.isEmpty {
                PageGroup { HeroRow(.calendar, title: "Plan yok", detail: "“Her sabah 8'de hava durumunu söyle” de, yapayım.", tone: .calm) }
            } else {
                PageGroup {
                    ForEach(plans) { one in RemovableRow(RowLabel(one.title).detail(one.detail), isEditing: isEditing) { remove(one) } }
                }
            }
        }
    }
}
