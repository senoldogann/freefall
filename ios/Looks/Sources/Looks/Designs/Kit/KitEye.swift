import SwiftUI

/// How large the talk button is in the middle of a stage, for the stage itself and for the ground that is drawn around it.
struct KitReach {
    /// Of the height of the stage.
    let share: CGFloat
    /// In points.
    let most: CGFloat

    /// The radius.
    func callAsFunction(_ size: CGSize) -> CGFloat { min(size.height * share, size.width * 0.42, most) }
}

/// The talk button of a look that is a place and not a thing: the sign alone, in the room that the ground leaves free for it.
struct KitEye: View {
    let flight: Flight
    let reach: KitReach
    /// The sign against the radius of its room.
    var sign: CGFloat = 0.72
    var ink: Ink = .ink

    var body: some View {
        GeometryReader { area in
            let radius = reach(area.size)
            KitPhaseSign(flight: flight, scale: 0.5 * sign, ink: ink)
                .frame(width: radius * 2, height: radius * 2)
                .scaleEffect(flight.isPressed ? 0.90 : 1)
                .opacity(flight.isPressed ? 0.7 : 1)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }
}
