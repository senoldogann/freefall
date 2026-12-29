import Looks
import SwiftUI

/// The page "Eşleşme" in every state worth a look.
@MainActor
enum PairingSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("pairing", bar: .back) { page(.notYet) },
            PageSample("pairing-waiting", bar: .back) { page(.waiting(name: "Freefall 4821")) },
            PageSample("pairing-done", bar: .back) { page(.done) },
            PageSample("pairing-late", bar: .back) { page(.failed(.tooLate)) },
            PageSample("pairing-offline", bar: .back) { page(.failed(.noWiFi)) },
            PageSample("pairing-refused", bar: .back) { page(.failed(.refused)) },
            PageSample("pairing-ended", bar: .back) { page(.ended) },
        ]
    }

    private static func page(_ state: PairingState) -> PairingScreen { PairingScreen(state: state, begin: {}) }
}
