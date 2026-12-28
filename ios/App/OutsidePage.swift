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

    var body: some View {
        OutsideScreen(state: state, actions: OutsideActions(turnOn: turnOn, turnOff: turnOff, logIn: logIn, workAlone: { $0 ? Assistant.shared.leaveMac() : Assistant.shared.takeMacBack() }))
            // ends with the page, so that no browser opens long after the owner has left it
            .task(id: isAskingForLogin) {
                guard isAskingForLogin else { return }
                await openLogin()
                isAskingForLogin = false
            }
    }

    private var state: OutsideState {
        var state = ownWay.shown(isMacThere: Assistant.shared.isMacThere, alone: Assistant.shared.shownAlone, mind: Assistant.shared.mind.shown)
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

extension Assistant {
    /// How the switch "Mac olmadan çalış" stands.
    var shownAlone: OutsideState.Alone {
        if alone.isOn { return isMacThere ? .beginning : .on }
        return whyNotAlone.map { .impossible($0) } ?? .off
    }
}

extension OwnWay {
    /// How it is doing, for the page "Dışarıda" and for the line about it on the page "Ayarlar".
    func shown(isMacThere: Bool, alone: OutsideState.Alone, mind: String?) -> OutsideState {
        OutsideState(power: isOn ? .on : .off, offBecause: offBecause, door: door, isPairedWithItself: state.isPairedWithItself == true, network: network, isMacThere: isMacThere, hasOtherNetwork: hasOtherNetwork, alone: alone, mind: mind, problem: nil)
    }

    private var offBecause: OutsideState.OffReason {
        switch standing {
        case .replaced: .otherVPN
        case .notStarted: .stopped
        case nil, .on, .switchedOff, .neverSetUp: .hisChoice
        }
    }

    private var door: OutsideState.Door {
        if state.hasWay { return .open }
        if !state.isIntroduced { return .notPaired }
        // on mobile data nobody tries, and what failed before says nothing about the one thing that helps there
        if state.isShutOut { return .shutOut }
        return routeProblem.map { .failed($0) } ?? .opening
    }

    private var routeProblem: String? {
        switch state.routeFailure?.stage {
        case nil: nil
        case .engine, .tunnelInterface:
            "Freefall VPN'ini kapatıp tekrar aç."
        case .firstTCP, .listener, .secondTCP:
            "Wi-Fi'ye bağlanıp Freefall'ı yeniden aç."
        case .pairingCheck, .tls, .serviceDirectory, .service:
            "iPhone'un kilidini aç, Wi-Fi'ye bağlanıp yeniden dene."
        }
    }

    private var network: OutsideState.Network {
        if state.address != nil { return .joined }
        return state.problem.map { .failed($0) } ?? .loginNeeded
    }
}
