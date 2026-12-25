import SwiftUI

/// What cards and controls of a look are made of.
public enum Surface: Hashable, Sendable {
    /// Liquid Glass.
    case glass
    /// Liquid Glass that hardly covers what is behind it. With Reduce Transparency it becomes the usual one.
    case clearGlass
    /// The card colour of the palette with a hairline.
    case solid
}

/// What stands on the surface.
public enum SurfaceUse: Hashable, Sendable {
    /// Something to read.
    case card
    /// Something to press.
    case control
    /// Something to type in.
    case field
    /// The button that does the thing, in the deep colour. What is on it is drawn in `.onDeep`.
    case main
}

public extension View {
    /// Puts a view on glass or on a plain card, whichever the look is made of.
    func surface(_ use: SurfaceUse, in shape: some InsettableShape) -> some View { modifier(Surfacing(use: use, shape: shape)) }
}

private struct Surfacing<Outline: InsettableShape>: ViewModifier {
    let use: SurfaceUse
    let shape: Outline
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.accessibilityReduceTransparency) private var isOpaque
    @Environment(\.isPicture) private var isPicture

    func body(content: Content) -> some View {
        if look.surface == .solid || isPicture {
            content.background {
                shape
                    .fill(use == .main ? colors.deep : colors.card.opacity(look.surface == .solid ? 1 : 0.6))
                    .strokeBorder(use == .main || look.surface != .solid ? .clear : colors.line, lineWidth: 1)
                    .overlay { if look.surface != .solid, use != .main { GlassEdge(shape: shape) } }
            }
        } else {
            #if os(iOS)
            content.glassEffect(glass, in: shape)
            #else
            // the tint of glass needs the window server, which the pictures of LooksShots do without
            content.background { if use == .main { shape.fill(colors.deep.opacity(0.92)) } }.glassEffect(glass, in: shape)
            #endif
        }
    }

    private struct GlassEdge: View {
        let shape: Outline

        /// Light along the edge, as glass has it. Pictures are drawn without the glass of iOS.
        var body: some View {
            let light = Shade(0xFFFFFF, opacity: 1).color
            shape.strokeBorder(LinearGradient(colors: [light.opacity(0.55), light.opacity(0.10), light.opacity(0.30)], startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1.6)
            shape.strokeBorder(.line, lineWidth: 0.7)
        }
    }

    private var glass: Glass {
        let plain: Glass = look.surface == .clearGlass && !isOpaque ? .clear : .regular
        return switch use {
        case .card: plain
        case .control: plain.interactive()
        case .field: plain.tint(colors.ground.opacity(0.35)).interactive()
        case .main: plain.tint(colors.deep).interactive()
        }
    }
}
