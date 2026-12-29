import Looks
import SwiftUI

/// Fills the page "Mac olmadan kur" of the package: what is ready, what is missing, and the one next step.
struct SetupPage: View {
    let ownWay: OwnWay
    let mind: OwnMind
    /// What went wrong with the last thing he did here.
    @State private var problem: String?
    @State private var isTurningOn = false
    @State private var place: SettingsPlace?

    var body: some View {
        SetupScreen(state: SetupState(ownWay, mind, isTurningOn: isTurningOn, problem: problem), actions: actions)
            .navigationDestination(item: $place) { place in
                switch place {
                case .pairing: PairingPage(ownWay: ownWay)
                default: OwnKeyPage(mind: mind)
                }
            }
            .task {
                ownWay.look()
                await mind.lookAgain()
            }
    }

    private var actions: SetupActions {
        SetupActions(
            turnOnTunnel: {
                guard !isTurningOn else { return }
                (problem, isTurningOn) = (nil, true)
                Task {
                    do { try await ownWay.turnOn() } catch { problem = error.localizedDescription }
                    isTurningOn = false
                }
            },
            openPairing: { place = .pairing },
            loadImage: { Task { do { try await ownWay.seeToImage() } catch { problem = error.localizedDescription } } },
            openOwnKey: { place = .ownKey }
        )
    }
}

extension SetupState {
    @MainActor
    init(_ way: OwnWay, _ mind: OwnMind, isTurningOn: Bool, problem: String?) {
        let pairing = PairingState(way.state)
        self.init(
            tunnel: Tunnel(isOn: way.isOn, isTurningOn: isTurningOn, state: way.state, pairing: pairing, problem: problem ?? way.routeProblem),
            pairing: pairing, image: ScreenImage(way.state.image), ownKey: OwnKeyState(mind)
        )
    }
}

extension SetupState.Tunnel {
    init(isOn: Bool, isTurningOn: Bool, state: RouteWire.State, pairing: PairingState, problem: String?) {
        self = if isTurningOn {
            .starting
        } else if !isOn {
            problem.map { .failed($0) } ?? .off
        } else if state.hasWay || pairing != .done {
            // without the pairing there is nothing to go in with, and that is the next step
            .on
        } else if state.isShutOut {
            .shutOut
        } else {
            problem.map { .failed($0) } ?? .starting
        }
    }
}

extension SetupState.ScreenImage {
    init(_ image: RouteWire.Image?) {
        self = switch image {
        case .ready: .ready
        // somebody is just looking
        case .loading, nil: .loading
        case .needsWiFi: .needsWiFi
        // iOS says "DeviceLocked" to whoever brings an image to a locked phone
        case let .failed(why) where why.localizedCaseInsensitiveContains("locked"): .needsUnlock
        case let .failed(why): .failed(Self.words(for: why))
        }
    }

    private static func words(for why: String) -> String {
        if why.hasPrefix("noDisk") || why.hasPrefix("NSURLErrorDomain") { return localized("Dosya indirilemedi. İnternetine bakıp yeniden dene.") }
        if why.hasPrefix("noTicket") { return localized("Apple bu telefon için onay vermedi. Birazdan yeniden dene.") }
        if why == "the last time was not finished" { return localized("Son deneme yarıda kaldı. Biraz sonra yeniden dene.") }
        return localized("Telefon dosyayı almadı. Kilidini açık tutup yeniden dene.")
    }
}
