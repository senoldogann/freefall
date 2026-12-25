import SwiftUI

struct SilkBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0x047857, kind: .silk) }
}
