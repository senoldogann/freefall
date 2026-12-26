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
            PageSample("settings-alarms", bar: .backAndEdit) { AlarmsScreen(alarms: alarms, isEditing: false, remove: { _ in }) },
            PageSample("settings-plans", bar: .backAndEditing) { PlansScreen(plans: plans, isEditing: true, remove: { _ in }) },
            PageSample("settings-no-plans", bar: .back) { PlansScreen(plans: [], isEditing: false, remove: { _ in }) },
            PageSample("settings-no-alarms", bar: .back) { AlarmsScreen(alarms: [], isEditing: false, remove: { _ in }) },
            PageSample("settings-many-alarms", bar: .backAndEditing) { AlarmsScreen(alarms: many, isEditing: true, remove: { _ in }) },
        ]
    }

    private static func usual(_ taste: Taste) -> SettingsState {
        SettingsState(
            connection: Connection(isMacThere: true, outside: .everywhere), look: taste.look, isLoud: true, voice: "Ela", brain: "Claude", remembered: 14,
            asking: Asking(mode: "Akıllı", isFullTrust: false), permissions: permissions(.given, .given, .given), alarms: alarms, plans: plans
        )
    }

    /// Nothing is connected, permissions are missing, and full trust is on.
    private static func first(_ taste: Taste) -> SettingsState {
        SettingsState(
            connection: Connection(isMacThere: false, outside: .onlyAtHome), look: taste.look, isLoud: false, voice: "Ela", brain: nil, remembered: 0,
            asking: Asking(mode: "Tam yetki", isFullTrust: true), permissions: permissions(.given, .open, .refused), alarms: [], plans: []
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

    private static let plans = [
        ForLater(id: "1", title: "Hava durumunu söyle", detail: "Her gün 08.00"),
        ForLater(id: "2", title: "Annemi aramamı hatırlat, açmazsa WhatsApp'tan iyi olup olmadığını sor", detail: "Her pazar 18.00"),
    ]
}
