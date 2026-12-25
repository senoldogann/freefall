import SwiftUI

/// The word itself, on the other side of the camera.
struct PosterMark: View {
    let flight: Flight

    var body: some View {
        if flight.phase == .asking {
            PosterStamp(phase: .asking).fill(.ink).padding(2).printed(.alarm)
        } else {
            PosterStamp(phase: flight.phase).fill(.signal).padding(1)
        }
    }
}
