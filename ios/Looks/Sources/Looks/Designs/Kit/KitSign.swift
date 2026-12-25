import SwiftUI

/// The sign of the phase, silent for VoiceOver because the stage already says what it is.
struct KitPhaseSign: View {
    let flight: Flight
    var cut = Cut(.sanFrancisco, .title, .bold)
    var scale: CGFloat = 0.28
    /// The colour that can be read on what lies behind the sign: `.onSignal` only where that is filled with the signal.
    var ink: Ink = .ink
    @Environment(\.lettering) private var lettering
    @Environment(\.isEmblem) private var isEmblem

    var body: some View {
        Fitted { side in
            Sign(flight.phase.glyph)
                .font(lettering.font(cut, points: max(side * scale, 18)))
                .foregroundStyle(ink)
                .contentTransition(.symbolEffect(.replace))
        }
        .opacity(isEmblem ? 0 : 1)
        .accessibilityHidden(true)
    }
}

/// The talk button of a look that is a place and not a thing: clear glass over whatever lies behind it, as Apple keeps it for controls
/// on rich pictures.
struct KitTalk: View {
    let flight: Flight
    var size: CGFloat = 92
    @Environment(\.accessibilityReduceTransparency) private var isOpaque

    var body: some View {
        KitPhaseSign(flight: flight, scale: 0.42)
            .frame(width: size, height: size)
            .glassEffect(isOpaque ? .regular.interactive() : .clear.interactive(), in: .circle)
            .scaleEffect(flight.isPressed ? 0.94 : 1)
    }
}

/// Draws a shader over more room than the stage has, so that nothing of it is cut. It does not take part in the layout.
struct KitLight: View {
    let shader: Shader
    /// How much farther it reaches than the stage.
    var beyond = EdgeInsets(top: 75, leading: 20, bottom: 75, trailing: 20)

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(shader)
                .frame(width: area.size.width + beyond.leading + beyond.trailing, height: area.size.height + beyond.top + beyond.bottom)
                .offset(x: -beyond.leading, y: -beyond.top)
        }
        .accessibilityHidden(true)
    }
}
