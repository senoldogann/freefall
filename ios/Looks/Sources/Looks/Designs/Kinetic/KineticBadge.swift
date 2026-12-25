import SwiftUI

struct KineticBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0x1D4ED8, opacity: 1).color, kind: .contour) }
}
