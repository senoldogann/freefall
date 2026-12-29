import SwiftUI

/// The page "Dışarıda", where the owner lets Freefall work on this phone from within, so that it needs no Wi-Fi: one switch, and
/// below it what is needed.
public struct OutsideScreen: View {
    private let state: OutsideState
    private let actions: OutsideActions

    public init(state: OutsideState, actions: OutsideActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        let hero = state.hero
        PageScreen("Dışarıda") {
            PageGroup {
                HeroRow(hero.glyph, title: hero.title, detail: hero.detail, tone: hero.tone)
                SwitchRow("Dışarıda da çalış", isOn: Binding { state.power == .on || state.power == .turningOn } set: { $0 ? actions.turnOn() : actions.turnOff() })
                    .disabled(state.power == .turningOn || state.power == .turningOff)
                if let problem = state.problem { StatusLine(.warning, problem, tone: .urgent) }
            }
            if state.power == .on {
                PageGroup("Gerekenler") {
                    DoorRow(door: state.door)
                    LinkRow(RowLabel("Eşleşme").sign(.key).value(state.isPairedWithItself ? "Bu telefonla" : "Yapılmadı"), to: SettingsPlace.pairing)
                    if !state.isAlone {
                        NetworkRow(network: state.network, logIn: actions.logIn)
                        MacRow(isThere: state.isMacThere)
                    }
                }
                alone
                PageGroup("Açıkken") {
                    StatusLine(.shield, "Tailscale uygulaması kapalı kalır. Mac'ine ve öteki cihazlarına ben ulaştırırım.", tone: .calm)
                    if !state.isAlone { Self.privacy }
                }
            } else {
                // it can always be taken back
                if state.isAlone { alone }
                PageGroup("Açarsan") {
                    StatusLine(.phone, "Ekranı telefonun içinden okur ve dokunurum, Wi-Fi gerekmez.", tone: .calm)
                    StatusLine(.warning, "Tailscale uygulaması kapanır. Onun işini de ben görürüm.", tone: .urgent)
                    Self.privacy
                }
                PageGroup("Gerekenler") {
                    ValueRow(RowLabel("VPN izni").sign(.key).detail("Açınca iOS bir kez sorar"))
                    ValueRow(RowLabel("Tailscale hesabın").sign(.person).detail("Açınca bir kez giriş yaparsın"))
                    ValueRow(RowLabel("Mac").sign(.mac).detail("Açık olmalı, aynı hesapla Tailscale kurulu olmalı"))
                }
            }
        }
    }

    private var alone: some View {
        PageGroup("Mac", note: state.aloneNote) {
            SwitchRow("Mac olmadan çalış", isOn: Binding { state.isAlone } set: { actions.workAlone($0) })
                .disabled(!state.canChangeAlone)
            LinkRow(state.mind.map { RowLabel("Kendi anahtarın").sign(.key).value($0) } ?? RowLabel("Kendi anahtarın").sign(.key).urgent("Yok"), to: SettingsPlace.ownKey)
            LinkRow(RowLabel("Mac olmadan kur").sign(.phone).detail("Neyin eksik olduğunu adım adım gösterir"), to: SettingsPlace.setup)
            StatusLine(.mac, state.isAlone ? "Mac'in telefona girmiyor. Planladığın işler, çok adımlı işler ve hafızam Mac'te bekliyor." : "Açarsan her şeyi bu telefon yapar. Planladığın işler, çok adımlı işler ve hafızam şimdilik Mac'te bekler.", tone: .calm)
        }
    }

    private static var privacy: some View {
        StatusLine(.eye, "Okuduğum sayfa bugünkü gibi Mac'ine, oradan da düşünen modele gider.", tone: .calm)
    }
}

private struct DoorRow: View {
    let door: OutsideState.Door

    var body: some View {
        let label = RowLabel("Bu telefonun kapısı").sign(.phone)
        switch door {
        case .open: DoneRow(label.value("Açık"))
        case .opening: WaitingRow(label.value("Açılıyor"))
        case let .failed(reason): ValueRow(label.urgent("Açılamadı").detail(reason))
        case .shutOut: ValueRow(label.urgent("Kapalı").detail("Uçak modunu birkaç saniye aç, sonra kapat. iOS kapıyı mobil veri açıkken açmıyor; bir kez açılınca açık kalır."))
        case .notPaired: ValueRow(label.urgent("Eşleşme gerekiyor").detail("Bu telefonla eşleş ya da Mac'ine bir kez bağlan."))
        }
    }
}

private struct NetworkRow: View {
    let network: OutsideState.Network
    let logIn: () -> Void

    var body: some View {
        let label = RowLabel("Tailscale ağın").sign(.globe)
        switch network {
        case .joined: DoneRow(label.value("Bağlı"))
        case .loginComing: WaitingRow(label.value("Sayfa geliyor"))
        case .loginNeeded: ButtonRow(label.action("Giriş yap").wrong("Tailscale hesabınla bir kez giriş yapman gerekiyor."), action: logIn)
        case let .failed(reason): ButtonRow(label.action("Giriş yap").wrong(reason), action: logIn)
        }
    }
}

private struct MacRow: View {
    let isThere: Bool

    var body: some View {
        let label = RowLabel("Mac").sign(.mac)
        if isThere { DoneRow(label.value("Bağlı")) } else { ValueRow(label.urgent("Bağlı değil").detail("Mac'ini uyandır, Tailscale'i de açık olsun.")) }
    }
}
