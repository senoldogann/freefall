import SwiftUI

struct LampBadge: View {
    let flight: Flight
    var body: some View { KitBadge(flight: flight, fill: 0xC9840A, kind: .filament) }
}
