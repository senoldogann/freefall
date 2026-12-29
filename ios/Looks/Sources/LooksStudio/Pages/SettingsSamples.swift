import Looks
import SwiftUI

/// The page "Ayarlar" and the small ones behind it that belong to nobody else. All names and texts are made up.
@MainActor
enum SettingsSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("settings", bar: .done) { SettingsScreen(state: usual(taste), actions: .none) },
            PageSample("settings-first", bar: .done) { SettingsScreen(state: first(taste), actions: .none) },
            PageSample("settings-permissions", bar: .back) { PermissionsScreen(permissions: permissions(.given, .open, .refused), allow: { _ in }) },
            PageSample("settings-alarms", bar: .backAndEdit) { AlarmsScreen(alarms: .listed(alarms), isEditing: false, remove: { _ in }) },
            PageSample("settings-plans", bar: .backAndEditing) { PlansScreen(plans: .current(plans), removal: nil, isMacThere: true, isAlone: false, isEditing: true, remove: { _ in }) },
            phonePlans("plans-phone", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [DuePlan(plan: weather, until: "08.30")], troubles: [], plans: [weather, reminders, mother], atTheMac: [], canTell: true)),
            phonePlans("plans-phone-editing", bar: .backAndEditing, isEditing: true, PhonePlansState(due: [], troubles: [], plans: [weather, reminders, mother], atTheMac: [], canTell: true)),
            phonePlans("plans-phone-later", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [], troubles: [
                PlanTrouble(id: "1", task: weather.task, at: "Bugün 08.00", kind: .missed), PlanTrouble(id: "2", task: "Alışveriş listesini Notlar'a yaz", at: "Dün 10.00", kind: .uncertain),
            ], plans: [weather, reminders], atTheMac: plans, canTell: true)),
            phonePlans("plans-phone-long", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [DuePlan(plan: mother, until: "18.30")], troubles: [], plans: [weather, mother], atTheMac: [], canTell: true)),
            phonePlans("plans-phone-silent", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [], troubles: [], plans: [reminders, mother], atTheMac: [], canTell: false)),
            phonePlans("plans-phone-none", bar: .back, isEditing: false, PhonePlansState(due: [], troubles: [], plans: [], atTheMac: [], canTell: false)),
            PageSample("settings-no-plans", bar: .back) { PlansScreen(plans: .current([]), removal: nil, isMacThere: true, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-no-alarms", bar: .back) { AlarmsScreen(alarms: .listed([]), isEditing: false, remove: { _ in }) },
            PageSample("settings-alarms-unavailable", bar: .back) { AlarmsScreen(alarms: .unavailable, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-unseen", bar: .back) { PlansScreen(plans: .unseen, removal: nil, isMacThere: false, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-last-empty", bar: .back) { PlansScreen(plans: .saved([]), removal: nil, isMacThere: false, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-last", bar: .back) { PlansScreen(plans: .saved(plans), removal: nil, isMacThere: false, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-reconnecting", bar: .back) { PlansScreen(plans: .saved(plans), removal: nil, isMacThere: true, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-removal-waiting", bar: .back) { PlansScreen(plans: .current(plans), removal: .waiting, isMacThere: true, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans-removal-uncertain", bar: .back) { PlansScreen(plans: .saved(plans), removal: .uncertain, isMacThere: false, isAlone: false, isEditing: false, remove: { _ in }) },
            PageSample("settings-many-alarms", bar: .backAndEditing) { AlarmsScreen(alarms: .listed(many), isEditing: true, remove: { _ in }) },
        ]
    }

    private static func usual(_ taste: Taste) -> SettingsState {
        SettingsState(
            connection: Connection(isMacThere: true, isAlone: false, outside: .everywhere), look: taste.look, isLoud: true, voice: "Ela", brain: "Claude", remembered: 14,
            asking: Asking(mode: "Akıllı", isFullTrust: false), showsTouches: true, permissions: permissions(.given, .given, .given), alarms: .listed(alarms), plans: .current(plans)
        )
    }

    /// Nothing is connected, permissions are missing, and full trust is on.
    private static func first(_ taste: Taste) -> SettingsState {
        SettingsState(
            connection: Connection(isMacThere: false, isAlone: false, outside: .onlyAtHome), look: taste.look, isLoud: false, voice: "Ela", brain: nil, remembered: 0,
            asking: Asking(mode: "Tam yetki", isFullTrust: true), showsTouches: false, permissions: permissions(.given, .open, .refused), alarms: .listed([]), plans: .unseen
        )
    }

    private static func permissions(_ calendar: PermissionState.Answer, _ reminders: PermissionState.Answer, _ place: PermissionState.Answer) -> [PermissionState] {
        [
            PermissionState(id: "alarms", title: "Alarm ve sayaç", glyph: .alarm, answer: .given),
            PermissionState(id: "calendar", title: "Takvim", glyph: .calendar, answer: calendar),
            PermissionState(id: "reminders", title: "Anımsatıcılar", glyph: .list, answer: reminders),
            PermissionState(id: "place", title: "Bulunduğun yerin havası", glyph: .weather, answer: place),
        ]
    }

    private static let alarms = [
        ForLater(id: "1", title: "Yarın 07.00", detail: "Uçak"),
        ForLater(id: "2", title: "Hafta içi her gün 08.30", detail: nil),
    ]

    private static let many = (6..<20).map { hour in
        ForLater(id: "\(hour)", title: "Her pazartesi, çarşamba ve cuma \(hour < 10 ? "0" : "")\(hour).45", detail: hour % 3 == 0 ? "Fizik tedavi egzersizlerini yap, sonra ilacını al" : nil)
    }

    private static func phonePlans(_ name: String, bar: PageSample.Bar, isEditing: Bool, _ state: PhonePlansState) -> PageSample {
        PageSample(name, bar: bar) { PhonePlansScreen(state: state, isEditing: isEditing, actions: .none) }
    }

    private static let weather = PhonePlan(id: "1", task: "Hava durumunu söyle", when: "Her gün 08.00")
    private static let reminders = PhonePlan(id: "2", task: "Anımsatıcılar'da bugün ne varsa oku", when: "Hafta içi 19.00")
    private static let mother = PhonePlan(id: "3", task: "Annemi aramamı hatırlat, açmazsa WhatsApp'tan iyi olup olmadığını sor", when: "Her pazar 18.00")

    private static let plans = [
        ForLater(id: "1", title: "Hava durumunu söyle", detail: "Her gün 08.00"),
        ForLater(id: "2", title: "Annemi aramamı hatırlat, açmazsa WhatsApp'tan iyi olup olmadığını sor", detail: "Her pazar 18.00"),
    ]
}
