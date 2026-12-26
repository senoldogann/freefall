import SwiftUI

/// Where a thumb rests that holds the phone, and how far it reaches from there.
enum ThumbReach {
    /// Above an answer that is unfolded it is a small one, clear of the buttons in the corner over it.
    static func button(in size: CGSize) -> CGFloat { size.height < 120 ? size.height * 0.36 : min(82, size.height / 2 - 2) }

    static func centre(in size: CGSize) -> CGPoint {
        let radius = button(in: size)
        return CGPoint(x: size.width - radius - 6, y: size.height - radius - 2)
    }

    /// From the middle of the button to the signs on the arc.
    static func keys(in size: CGSize) -> CGFloat { min(182, size.width - button(in: size) - 43, size.height - button(in: size) - 37) }
}

/// A glazed button where the thumb rests.
struct ThumbStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let (centre, radius) = (ThumbReach.centre(in: area.size), ThumbReach.button(in: area.size))
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).glazedButton(.boundingRect, .float(flight.level), .float(flight.isPressed ? 1 : 0), .color(flight.phase == .failed ? colors.alert : Shade(0xD8452F, opacity: 1).color)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.42, ink: .onDeep) }
                .frame(width: radius * 2, height: radius * 2)
                .scaleEffect(flight.isPressed ? 0.96 : 1)
                .position(centre)
        }
        .contentShape(ThumbButtonShape())
    }
}

/// Sheets of ivory paper around the button. The voice runs through them as a wave.
struct ThumbPaper: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        let centre = ThumbReach.centre(in: stage.size)
        Rectangle().fill(
            ShaderLibrary.bundle(.module).paperArcs(
                .boundingRect, .float(flight.time), .float(flight.level), .float2(stage.minX + centre.x, stage.minY + centre.y), .float(ThumbReach.button(in: stage.size) * 1.25),
                .color(colors.ground), .color(colors.card)
            )
        )
    }
}

/// Only the button is the button; what lies around it is paper.
private struct ThumbButtonShape: Shape {
    func path(in rect: CGRect) -> Path {
        let (centre, radius) = (ThumbReach.centre(in: rect.size), ThumbReach.button(in: rect.size))
        return Path(ellipseIn: CGRect(x: centre.x - radius, y: centre.y - radius, width: radius * 2, height: radius * 2))
    }
}
