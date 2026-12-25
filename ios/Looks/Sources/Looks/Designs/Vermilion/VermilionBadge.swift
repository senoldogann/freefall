import SwiftUI

struct VermilionBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xC4342A, kind: .sun) }
}
