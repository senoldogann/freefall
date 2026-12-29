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
            phonePlans("plans-phone", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [DuePlan(plan: weather, until: said("08.30", "8:30 AM"))], troubles: [], plans: [weather, reminders, mother], atTheMac: [], canTell: true)),
            phonePlans("plans-phone-editing", bar: .backAndEditing, isEditing: true, PhonePlansState(due: [], troubles: [], plans: [weather, reminders, mother], atTheMac: [], canTell: true)),
            phonePlans("plans-phone-later", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [], troubles: [
                PlanTrouble(id: "1", task: weather.task, at: said("Bugün 08.00", "Today 8:00 AM"), kind: .missed), PlanTrouble(id: "2", task: said("Alışveriş listesini Notlar'a yaz", "Write the shopping list into Notes"), at: said("Dün 10.00", "Yesterday 10:00 AM"), kind: .uncertain),
            ], plans: [weather, reminders], atTheMac: plans, canTell: true)),
            phonePlans("plans-phone-long", bar: .backAndEdit, isEditing: false, PhonePlansState(due: [DuePlan(plan: mother, until: said("18.30", "6:30 PM"))], troubles: [], plans: [weather, mother], atTheMac: [], canTell: true)),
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
            connection: Connection(isMacThere: true, isAlone: false, outside: .everywhere), look: taste.look, isLoud: true, voice: said("Ela", "iPhone"), brain: "Claude", remembered: 14,
            asking: Asking(mode: said("Akıllı", "Smart"), isFullTrust: false), showsTouches: true, permissions: permissions(.given, .given, .given), alarms: .listed(alarms), plans: .current(plans)
        )
    }

    /// Nothing is connected, permissions are missing, and full trust is on.
    private static func first(_ taste: Taste) -> SettingsState {
        SettingsState(
            connection: Connection(isMacThere: false, isAlone: false, outside: .onlyAtHome), look: taste.look, isLoud: false, voice: said("Ela", "iPhone"), brain: nil, remembered: 0,
            asking: Asking(mode: said("Tam yetki", "Full trust"), isFullTrust: true), showsTouches: false, permissions: permissions(.given, .open, .refused), alarms: .listed([]), plans: .unseen
        )
    }

    private static func permissions(_ calendar: PermissionState.Answer, _ reminders: PermissionState.Answer, _ place: PermissionState.Answer) -> [PermissionState] {
        [
            PermissionState(id: "alarms", title: said("Alarm ve sayaç", "Alarms and timers"), glyph: .alarm, answer: .given),
            PermissionState(id: "calendar", title: said("Takvim", "Calendar"), glyph: .calendar, answer: calendar),
            PermissionState(id: "reminders", title: said("Anımsatıcılar", "Reminders"), glyph: .list, answer: reminders),
            PermissionState(id: "place", title: said("Bulunduğun yerin havası", "Weather where you are"), glyph: .weather, answer: place),
        ]
    }

    private static var alarms: [ForLater] { [
        ForLater(id: "1", title: said("Yarın 07.00", "Tomorrow 7:00 AM"), detail: said("Uçak", "Flight")),
        ForLater(id: "2", title: said("Hafta içi her gün 08.30", "Weekdays at 8:30 AM"), detail: nil),
    ] }

    private static var many: [ForLater] { (6..<20).map { hour in
        ForLater(id: "\(hour)", title: said("Her pazartesi, çarşamba ve cuma", "Every Monday, Wednesday and Friday") + " \(hour < 10 ? "0" : "")\(hour).45", detail: hour % 3 == 0 ? said("Fizik tedavi egzersizlerini yap, sonra ilacını al", "Do your exercises, then take your medicine") : nil)
    } }

    private static func phonePlans(_ name: String, bar: PageSample.Bar, isEditing: Bool, _ state: PhonePlansState) -> PageSample {
        PageSample(name, bar: bar) { PhonePlansScreen(state: state, isEditing: isEditing, actions: .none) }
    }

    private static var weather: PhonePlan { PhonePlan(id: "1", task: said("Hava durumunu söyle", "Tell me the weather"), when: said("Her gün 08.00", "Every day 8:00 AM")) }
    private static var reminders: PhonePlan { PhonePlan(id: "2", task: said("Anımsatıcılar'da bugün ne varsa oku", "Read what's in Reminders for today"), when: said("Hafta içi 19.00", "Weekdays 7:00 PM")) }
    private static var mother: PhonePlan { PhonePlan(id: "3", task: said("Annemi aramamı hatırlat, açmazsa WhatsApp'tan iyi olup olmadığını sor", "Remind me to call my mom, and if she doesn't answer, ask her on WhatsApp whether she's fine"), when: said("Her pazar 18.00", "Every Sunday 6:00 PM")) }

    private static var plans: [ForLater] { [
        ForLater(id: "1", title: said("Hava durumunu söyle", "Tell me the weather"), detail: said("Her gün 08.00", "Every day 8:00 AM")),
        ForLater(id: "2", title: said("Annemi aramamı hatırlat, açmazsa WhatsApp'tan iyi olup olmadığını sor", "Remind me to call my mom, and if she doesn't answer, ask her on WhatsApp whether she's fine"), detail: said("Her pazar 18.00", "Every Sunday 6:00 PM")),
    ] }
}
