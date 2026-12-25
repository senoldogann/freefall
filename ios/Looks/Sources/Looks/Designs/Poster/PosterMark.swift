import SwiftUI

/// The word itself, on the other side of the camera.
struct PosterMark: View {
    let flight: Flight

    var body: some View {
        PosterStamp(phase: flight.phase).fill(.signal).padding(1)
            .printed(flight.phase == .asking ? .alarm : .sheet)
    }
}
