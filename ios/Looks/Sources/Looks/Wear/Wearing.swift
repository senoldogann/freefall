import SwiftUI

public extension View {
    /// Shows everything inside in the look, the letters and the size that the owner chose. A change is animated.
    func wearing(_ taste: Taste) -> some View {
        let look = Look.named(taste.look)
        return modifier(Wearing(look: look, family: taste.family, size: taste.size.step, scheme: look.scheme))
    }

    /// For the Dynamic Island, which is always dark. iOS cuts it off at 160 points, and a question with its two answers fills
    /// them at the usual text size, so text does not grow beyond that.
    func onIsland(wearing outfit: Outfit) -> some View {
        modifier(Wearing(look: Look.named(outfit.look), family: outfit.family, size: nil, scheme: .dark))
            .environment(\.isDrawnByIOS, true)
            .dynamicTypeSize(...DynamicTypeSize.large)
    }

    /// For a card on the lock screen, in the fixed colours of the outfit. It has the same 160 points, but less to show.
    func onCard(wearing outfit: Outfit) -> some View {
        modifier(Wearing(look: Look.named(outfit.look), family: outfit.family, size: nil, scheme: outfit.scheme))
            .environment(\.isDrawnByIOS, true)
            .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}

struct Wearing: ViewModifier {
    let look: Look
    let family: Family?
    /// Nil leaves the size to iOS, and light or dark as well.
    let size: DynamicTypeSize?
    let scheme: ColorScheme?
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.dynamicTypeSize) private var systemSize
    @Environment(\.colorScheme) private var systemScheme
    @Environment(\.colorSchemeContrast) private var contrast

    func body(content: Content) -> some View {
        let worn = isStill ? look.calmed : look
        content
            .typeset(\.body)
            .foregroundStyle(.ink)
            .tint(look.palette.signalText.shade(scheme ?? systemScheme, contrast).color)
            .environment(\.look, worn)
            .environment(\.family, family)
            .environment(\.colorScheme, scheme ?? systemScheme)
            .dynamicTypeSize(size ?? systemSize)
            .animation(worn.motion.flow, value: Choice(look: look.id, family: family, size: size))
    }

    private struct Choice: Equatable {
        let look: Look.ID
        let family: Family?
        let size: DynamicTypeSize?
    }
}

private extension Look {
    var calmed: Look { moving(motion.calmed) }
}

extension EnvironmentValues {
    /// Whether a picture shows nothing but the stage of a look on its ground.
    @Entry var isStageOnly = false
    /// Leaves out everything that lies on the ground and the stage, for whoever looks whether it can be read there.
    @Entry var isBare = false
    /// Draws the thing itself without a sign on it.
    @Entry var isEmblem = false
}
