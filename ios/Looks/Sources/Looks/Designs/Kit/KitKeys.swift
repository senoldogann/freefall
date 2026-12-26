import SwiftUI

/// The four quick requests of a look that shows signs instead of sentences.
struct KitKeys: View {
    enum Form {
        /// Signs with their names, next to each other on nothing.
        case bare
        /// The same on one piece of glass.
        case dock
        /// Each on a key of its own.
        case squares
        /// Two rows of large keys.
        case wall
        /// Around the stage.
        case orbit
        /// Beside the stage, below each other.
        case rail
        /// On the arc that a thumb draws around the button in the lower corner.
        case arc

        var isInRow: Bool {
            switch self {
            case .bare, .dock, .squares, .wall: true
            case .orbit, .rail, .arc: false
            }
        }
    }

    let parts: HomeParts
    let form: Form
    @Environment(\.look) private var look
    @Environment(\.showsKeys) private var isShown

    var body: some View {
        switch form {
        case .bare: row(spacing: 0).padding(.bottom, 2)
        case .dock: row(spacing: 0).padding(.horizontal, 6).surface(.control, in: look.corners[\.card])
        case .squares:
            HStack(spacing: 10) {
                ForEach(QuickRequest.usual) { parts.namedKey($0).surface(.control, in: look.corners[\.button]) }
            }
        case .wall:
            Grid(horizontalSpacing: 10, verticalSpacing: 10) {
                ForEach([0, 2], id: \.self) { start in
                    GridRow { ForEach(QuickRequest.usual[start..<start + 2]) { parts.wideKey($0).surface(.control, in: look.corners[\.button]) } }
                }
            }
        case .orbit: orbit
        case .arc: arc
        case .rail:
            parts.stage.overlay {
                GeometryReader { area in
                    // they get smaller with the stage, but never too small for a thumb
                    let size = min((area.size.height - 3 * 8) / 4, 58)
                    if isShown, size >= 44 {
                        VStack(spacing: 8) { ForEach(QuickRequest.usual) { parts.quickKey($0, size: size).surface(.control, in: .circle) } }
                            .frame(height: area.size.height)
                            .besideStage()
                    }
                }
            }
        }
    }

    private var arc: some View {
        parts.stage.overlay {
            GeometryReader { area in
                let (centre, reach) = (ThumbReach.centre(in: area.size), ThumbReach.keys(in: area.size))
                // where the button is as large as the arc, the signs would lie on it
                if isShown, reach > ThumbReach.button(in: area.size) + 62 {
                    ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                        let angle = Angle.degrees(184 + Double(index) * 27).radians
                        parts.quickKey(key, size: 58).surface(.control, in: .circle).position(x: centre.x + cos(angle) * reach, y: centre.y + sin(angle) * reach).besideStage()
                    }
                }
            }
        }
    }

    private func row(spacing: CGFloat) -> some View {
        HStack(spacing: spacing) { ForEach(QuickRequest.usual) { parts.namedKey($0) } }
    }

    /// The signs are on their way around the stage.
    private var orbit: some View {
        Fitted { side in
            let radius = (side - 60) / 2
            ZStack {
                // where the ring is small the signs would lie on the stage
                let hasRoom = isShown && side > 250
                let inner = max(side * (hasRoom ? 0.54 : 0.86), 88)
                parts.stage.frame(width: inner, height: inner)
                if hasRoom {
                    Circle().strokeBorder(.line, lineWidth: 1).frame(width: radius * 2, height: radius * 2).accessibilityHidden(true)
                    ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                        let angle = Angle.degrees(Double(index) * 90 - 45).radians
                        parts.quickKey(key, size: 58).surface(.control, in: .circle).offset(x: cos(angle) * radius, y: sin(angle) * radius).besideStage()
                    }
                }
            }
        }
    }
}

extension EnvironmentValues {
    /// Whether keys that stand around the stage are there now.
    @Entry var showsKeys = true
}
