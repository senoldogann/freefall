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
        PageScreen("Ayarlar") {
            PageGroup(nil, note: state.connection.advice) {
                HeroRow(state.connection.isWell ? state.connection.isAlone ? .phone : .mac : .warning, title: state.connection.title, detail: state.connection.detail, tone: state.connection.isWell ? .calm : .urgent)
                LinkRow(state.connection.row, to: SettingsPlace.outside)
            }
            if !missing.isEmpty { MissingPermissions(all: state.permissions, missing: missing, allow: actions.allow) }
            PageGroup("Görünüm ve ses") {
                LinkRow(RowLabel("Görünüm").sign(.palette).value(Look.named(state.look).name), to: SettingsPlace.appearance)
                LinkRow(RowLabel("Ses").sign(.voice).value(state.isLoud ? state.voice : "Kapalı"), to: SettingsPlace.voice)
            }
            PageGroup("Düşünme ve onay") {
                LinkRow(RowLabel("Beyin").sign(.brain).value(state.brain), to: state.connection.isAlone ? SettingsPlace.ownKey : .brain)
                LinkRow(RowLabel("Hafıza").sign(.memory).value(state.remembered == 0 ? nil : "\(state.remembered) kayıt"), to: SettingsPlace.memory)
                LinkRow(asking, to: SettingsPlace.trust)
                LinkRow(RowLabel("Kasa").sign(.vault), to: SettingsPlace.vault)
            }
            PageGroup("Çalışırken", note: "Bastığım yeri kısa bir an çerçeveyle gösteririm.") {
                SwitchRow(RowLabel("Dokunuşları göster").sign(.hand), isOn: Binding { state.showsTouches } set: { actions.showTouches($0) })
            }
            PageGroup(missing.isEmpty ? "Başlatma ve izinler" : "Başlatma") {
                LinkRow(RowLabel("Düğmelerle başlat").sign(.button), to: SettingsPlace.buttons)
                if missing.isEmpty { LinkRow(RowLabel("İzinler").sign(.key).value(state.permissions.summary), to: SettingsPlace.permissions) }
            }
            PageGroup("Zamanı gelince") {
                LinkRow(RowLabel("Alarmlar").sign(.alarm).value(state.alarms.summary).detail(state.alarms.rows.first?.title), to: SettingsPlace.alarms)
                LinkRow(RowLabel("Planlananlar").sign(.calendar).value(state.plans.summary).detail(state.plans.rows.first?.title), to: SettingsPlace.plans)
            }
        }
    }

    private var asking: RowLabel {
        let label = RowLabel("Ne kadar sorayım?").sign(.shield)
        return state.asking.isFullTrust ? label.urgent(state.asking.mode) : label.value(state.asking.mode)
    }

}

/// Stands where it is seen for as long as something is missing, and folds into one row afterwards.
private struct MissingPermissions: View {
    let all: [PermissionState]
    let missing: [PermissionState]
    let allow: (PermissionState) -> Void

    var body: some View {
        PageGroup("Eksik izinler", note: PermissionsScreen.reason) {
            ForEach(missing) { PermissionRow(permission: $0, allow: allow) }
            LinkRow(RowLabel("İzinler").sign(.key).value(all.summary), to: SettingsPlace.permissions)
        }
    }
}

/// The page "İzinler": what Freefall may do on the phone by itself.
public struct PermissionsScreen: View {
    static let reason = "İzin verirsen bunları Mac'in kapalıyken bile hemen yaparım."
    private let permissions: [PermissionState]
    private let allow: (PermissionState) -> Void

    public init(permissions: [PermissionState], allow: @escaping (PermissionState) -> Void) {
        self.permissions = permissions
        self.allow = allow
    }

    public var body: some View {
        PageScreen("İzinler") {
            PageGroup("Anında yaptıklarım", note: Self.reason) {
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
        case .given: ValueRow(label.value("Verildi"))
        case .open: ButtonRow(label.action("İzin ver")) { allow(permission) }
        case .refused: ButtonRow(label.action("Ayarlar'da aç")) { allow(permission) }
        }
    }
}
