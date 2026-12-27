import SwiftUI

/// The dial where there is room for one sign only. A question turns it orange, because it waits for the owner. While
/// something is being done its rim goes round, as on the first page, if there is room for a rim.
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
            Fitted { side in
                let hasRim = flight.phase == .working && side >= 26
                // a small dial has room for ticks or for a rim, but not for both
                AltimeterFace(altitude: flight.altitude, detail: !hasRim ? .low : side >= 40 ? .low : .needle)
                    .padding(hasRim ? side * 0.13 : 0)
                    .overlay { if hasRim { Arc(width: max(side * 0.07, 2.5), colour: .signal) } }
            }
        }
    }
}
