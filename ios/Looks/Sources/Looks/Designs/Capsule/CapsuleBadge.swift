import SwiftUI

struct CapsuleBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: Shade(0xE8EEF4, opacity: 1).color, kind: .capsule) }
}
