import SwiftUI

/// The drop where there is room for one sign only. The brush runs round it while something is being done. A question is the
/// seal, which is square and red and like nothing else.
struct InkBadge: View {
    let flight: Flight

    var body: some View {
        Fitted { side in
            let isLarge = side >= 40, hairs = isLarge ? 9 : 5
            switch flight.phase {
            case .idle: InkBlob(reach: 0, fingers: 0).fill(.ink).padding(side * 0.11)
            case .listening: InkHeard(fingers: isLarge ? 36 : 19).fill(.ink)
            case .working:
                InkEnso(round: 0.52 + 0.34 * (1 - flight.altitude), hairs: hairs, breadth: 0.165)
                    .fill(.ink)
                    // turning, the heavy end runs ahead and the hairs follow
                    .scaleEffect(x: side < 26 ? 1 : -1)
                    .turning(every: 1.7, isOn: side >= 26)
                // the drop feeds the brush
                InkBlob(reach: 0, fingers: 0).fill(.ink).padding(side * (0.28 + 0.06 * (1 - flight.altitude)))
            case .asking: InkSeal().padding(side * 0.02)
            case .landed: InkEnso(round: 1.10, hairs: hairs, breadth: 0.165).fill(.ink)
            case .failed:
                // ink that ran and dried: dark at its edge and pale inside
                let edge = max(side * 0.05, 1.2)
                InkRun().fill(.soft.opacity(0.42)).overlay { InkRun().stroke(.ink, lineWidth: edge) }.padding(edge / 2)
            }
        }
    }
}
