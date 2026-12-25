import SwiftUI

struct CapsuleBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xE8EEF4, kind: .capsule) }
}
