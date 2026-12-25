import SwiftUI

/// The sheet. When the owner has to decide a red one falls over it, and afterwards it falls off again.
struct PosterBackdrop: View {
    let flight: Flight
    @Environment(\.look) private var look

    var body: some View {
        let isAsking = flight.phase == .asking
        ZStack {
            Rectangle().fill(.ground)
            if isAsking {
                Rectangle().fill(.ground).printed(.alarm)
                    .transition(flight.isStill ? .opacity : .asymmetric(insertion: .move(edge: .top), removal: .move(edge: .bottom)))
                    // what leaves would otherwise lie behind the yellow at once
                    .zIndex(1)
            }
        }
        .animation(look.motion.drift, value: isAsking)
    }
}
