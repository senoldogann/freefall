import SwiftUI

struct KineticBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x1D4ED8, kind: .contour) }
}
