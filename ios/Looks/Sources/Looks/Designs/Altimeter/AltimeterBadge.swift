import SwiftUI

/// The dial where there is room for one sign only. A question turns it orange, because it waits for the owner.
struct AltimeterBadge: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering

    var body: some View {
        if flight.phase == .asking {
            Fitted { side in
                Sign(.question)
                    .font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: side * 0.56))
                    .foregroundStyle(.onSignal)
            }
            .background(.signal, in: .circle)
        } else {
            AltimeterFace(altitude: flight.altitude, isDetailed: false)
        }
    }
}
