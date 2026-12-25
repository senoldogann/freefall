import SwiftUI

struct ThumbBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xE25B45, kind: .sun) }
}
