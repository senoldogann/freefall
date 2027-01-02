import SwiftUI

/// The page "Ayarlar", in the order in which the owner looks for something. Its rows lead to a `SettingsPlace`.
public struct SettingsScreen: View {
    private let state: SettingsState
    private let actions: SettingsActions

    public init(state: SettingsState, actions: SettingsActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        let missing = state.permissions.filter { $0.answer != .given }
        PageScreen(localized("Ayarlar")) {
            PageGroup(nil, note: state.connection.advice) {
                HeroRow(state.connection.isWell ? state.connection.isAlone ? .phone : .mac : .warning, title: state.connection.title, detail: state.connection.detail, tone: state.connection.isWell ? .calm : .urgent)
                if let row = state.connection.row { LinkRow(row, to: SettingsPlace.outside) }
            }
            if !missing.isEmpty { MissingPermissions(all: state.permissions, missing: missing, allow: actions.allow) }
            PageGroup(localized("Görünüm ve ses")) {
                LinkRow(RowLabel(localized("Görünüm")).sign(.palette).value(Look.named(state.look).name), to: SettingsPlace.appearance)
                LinkRow(RowLabel(localized("Ses")).sign(.voice).value(state.isLoud ? state.voice : localized("Kapalı")), to: SettingsPlace.voice)
            }
            PageGroup(localized("Düşünme ve onay")) {
                LinkRow(RowLabel(localized("Beyin")).sign(.brain).value(state.brain), to: state.connection.isAlone ? SettingsPlace.ownKey : .brain)
                LinkRow(RowLabel(localized("Hafıza")).sign(.memory).value(state.remembered == 0 ? nil : localized("\(state.remembered) kayıt")), to: SettingsPlace.memory)
                LinkRow(asking, to: SettingsPlace.trust)
                // only the agent in this app fills in from it, and that one has no hands without a way of its own
                if state.connection.hasOwnWay { LinkRow(RowLabel(localized("Kasa")).sign(.vault), to: SettingsPlace.vault) }
            }
            PageGroup(missing.isEmpty ? localized("Başlatma ve izinler") : localized("Başlatma")) {
                LinkRow(RowLabel(localized("Düğmelerle başlat")).sign(.button), to: SettingsPlace.buttons)
                LinkRow(RowLabel(localized("Kamera kaydı")).sign(.camera).value(localized("Kilitte de çalışır")), to: SettingsPlace.record)
                if missing.isEmpty { LinkRow(RowLabel(localized("İzinler")).sign(.key).value(state.permissions.summary), to: SettingsPlace.permissions) }
            }
            PageGroup(localized("Zamanı gelince")) {
                LinkRow(RowLabel(localized("Alarmlar")).sign(.alarm).value(state.alarms.summary).detail(state.alarms.rows.first?.title), to: SettingsPlace.alarms)
                LinkRow(RowLabel(localized("Planlananlar")).sign(.calendar).value(state.plans.summary).detail(state.plans.rows.first?.title), to: SettingsPlace.plans)
            }
        }
    }

    private var asking: RowLabel {
        let label = RowLabel(localized("Ne kadar sorayım?")).sign(.shield)
        return state.asking.isFullTrust ? label.urgent(state.asking.mode) : label.value(state.asking.mode)
    }

}

/// Stands where it is seen for as long as something is missing, and folds into one row afterwards.
private struct MissingPermissions: View {
    let all: [PermissionState]
    let missing: [PermissionState]
    let allow: (PermissionState) -> Void

    var body: some View {
        PageGroup(localized("Eksik izinler"), note: PermissionsScreen.reason) {
            ForEach(missing) { PermissionRow(permission: $0, allow: allow) }
            LinkRow(RowLabel(localized("İzinler")).sign(.key).value(all.summary), to: SettingsPlace.permissions)
        }
    }
}

/// The page "İzinler": what Freefall may do on the phone by itself.
public struct PermissionsScreen: View {
    static var reason: String { localized("İzin verirsen bunları Mac'in kapalıyken bile hemen yaparım.") }
    private let permissions: [PermissionState]
    private let allow: (PermissionState) -> Void

    public init(permissions: [PermissionState], allow: @escaping (PermissionState) -> Void) {
        self.permissions = permissions
        self.allow = allow
    }

    public var body: some View {
        PageScreen(localized("İzinler")) {
            PageGroup(localized("Anında yaptıklarım"), note: Self.reason) {
                ForEach(permissions) { PermissionRow(permission: $0, allow: allow) }
            }
        }
    }
}

private struct PermissionRow: View {
    let permission: PermissionState
    let allow: (PermissionState) -> Void

    var body: some View {
        let label = RowLabel(permission.title).sign(permission.glyph)
        switch permission.answer {
        case .given: ValueRow(label.value(localized("Verildi")))
        case .open: ButtonRow(label.action(localized("İzin ver"))) { allow(permission) }
        case .refused: ButtonRow(label.action(localized("Ayarlar'da aç"))) { allow(permission) }
        }
    }
}
