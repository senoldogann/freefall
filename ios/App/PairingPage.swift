import Looks
import SwiftUI

/// Fills the page "Eşleşme" of the package with how the phone's pairing with itself is doing.
struct PairingPage: View {
    let ownWay: OwnWay
    @State private var problem: String?

    var body: some View {
        PairingScreen(state: PairingState(ownWay.state)) {
            Task { do { try await ownWay.invite() } catch { problem = error.localizedDescription } }
        }
        .alert(localized("Başlatamadım"), isPresented: Binding { problem != nil } set: { if !$0 { problem = nil } }, presenting: problem) { _ in Button(localized("Tamam")) {} } message: { Text($0) }
    }
}

extension PairingState {
    init(_ way: RouteWire.State) {
        self = switch way.invitation {
        case let .waiting(name): .waiting(name: name)
        case .failed(.late): .failed(.tooLate)
        case .failed(.noWiFi): .failed(.noWiFi)
        case .failed(.refused): .failed(.refused)
        // whoever answers at the door does not know the pairing any more (`remote/failure.rs`)
        case nil where way.isPairedWithItself == true && way.routeFailures?.contains { $0.error == "pairing_not_verified" } == true: .ended
        case nil: way.isPairedWithItself == true ? .done : .notYet
        }
    }
}
