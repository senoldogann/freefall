import Looks
import SwiftUI

/// Fills the page "Dışarıda" of the package with how Freefall's own tunnel is doing.
struct OutsidePage: View {
    let ownWay: OwnWay
    /// What the tunnel is becoming. Nil while it stays as it is.
    @State private var change: OutsideState.Power?
    @State private var isAskingForLogin = false
    @State private var problem: String?
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        OutsideScreen(state: state, actions: OutsideActions(turnOn: turnOn, turnOff: turnOff, logIn: logIn))
            .onChange(of: scenePhase) { _, phase in
                guard phase == .active else { return }
                ownWay.look()
            }
            // ends with the page, so that no browser opens long after the owner has left it
            .task(id: isAskingForLogin) {
                guard isAskingForLogin else { return }
                await openLogin()
                isAskingForLogin = false
            }
    }

    private var state: OutsideState {
        var state = ownWay.shown(isMacThere: Assistant.shared.isMacThere)
        if let change { state.power = change }
        if isAskingForLogin, state.network != .joined { state.network = .loginComing }
        state.problem = problem
        return state
    }

    private func turnOn() { turn(.turningOn) { try await ownWay.turnOn() } }

    private func turnOff() { turn(.turningOff) { try await ownWay.turnOff() } }

    private func turn(_ change: OutsideState.Power, _ work: @escaping () async throws -> Void) {
        guard self.change == nil else { return }
        problem = nil
        self.change = change
        Task {
            do { try await work() } catch { problem = error.localizedDescription }
            self.change = nil
        }
    }

    private func logIn() {
        problem = nil
        if let page = ownWay.state.login { openURL(page) } else { isAskingForLogin = true }
    }

    /// The page to sign in on arrives in the state of the tunnel some time after it was asked for.
    private func openLogin() async {
        let old = ownWay.state.problem
        do {
            try await ownWay.askForLogin()
            for _ in 0..<200 where ownWay.state.login == nil && ownWay.state.address == nil && ownWay.state.problem == old { try await Task.sleep(for: .milliseconds(100)) }
            if let page = ownWay.state.login {
                openURL(page)
            } else if ownWay.state.address == nil, ownWay.state.problem == old {
                problem = "Tailscale'in giriş sayfası gelmedi. Yeniden dene."
            }
        } catch is CancellationError {
            // the owner has left the page
        } catch {
            problem = error.localizedDescription
        }
    }
}

extension OwnWay {
    /// How it is doing, for the page "Dışarıda" and for the line about it on the page "Ayarlar".
    func shown(isMacThere: Bool) -> OutsideState {
        OutsideState(power: isOn ? .on : .off, door: door, network: network, isMacThere: isMacThere, hasOtherNetwork: hasOtherNetwork, problem: nil)
    }

    private var door: OutsideState.Door {
        if let routeProblem { return .failed(routeProblem) }
        if state.hasWay { return .open }
        if !state.isIntroduced { return .waitingForMac }
        return state.isShutOut ? .shutOut : .opening
    }

    private var routeProblem: String? {
        switch state.routeFailure?.stage {
        case nil: nil
        case .engine: "Bağlantı yanıtı okunamadı, Freefall VPN’ini kapatıp aç."
        case .tunnelInterface: "VPN bağlantısı bulunamadı, Freefall VPN’ini kapatıp aç."
        case .firstTCP: "iPhone bağlantıyı açmadı, Wi-Fi’ye bağlanıp yeniden dene."
        case .pairingCheck: "iPhone eşleşmeyi doğrulayamadı, kilidi açıp Mac’ine bağlan."
        case .listener: "iPhone tünel portu açmadı, Wi-Fi’deyken Freefall VPN’ini kapatıp aç."
        case .secondTCP: "Tünel portuna ulaşılamadı, Wi-Fi’ye yeniden bağlan."
        case .tls: "Güvenli tünel kurulamadı, iPhone’un kilidini açıp Freefall VPN’ini yeniden başlat."
        case .serviceDirectory: "Servis listesi alınamadı, iPhone’u kabloyla Mac’ine bağlayıp Xcode’u aç."
        case .service: "Geliştirici servisi açılamadı, iPhone’u kabloyla Mac’teki Xcode’a bağla."
        }
    }

    private var network: OutsideState.Network {
        if state.address != nil { return .joined }
        return state.problem.map { .failed($0) } ?? .loginNeeded
    }
}
