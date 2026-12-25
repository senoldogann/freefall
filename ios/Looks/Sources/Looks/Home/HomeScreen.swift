import SwiftUI

/// The main screen in the look that is worn.
public struct HomeScreen: View {
    private let parts: HomeParts
    @Environment(\.look) private var look
    @Environment(\.accessibilityReduceMotion) private var isStill

    /// `level` is how loud the owner speaks right now, 0...1. It is asked in every frame while listening.
    public init(state: HomeState, level: @escaping @MainActor () -> Double, actions: HomeActions) {
        parts = HomeParts(state: state, level: level, actions: actions)
    }

    public var body: some View {
        look.drawing.anyHome(parts)
            .animation(look.motion.flow, value: parts.flight.phase)
            .animation(look.motion.flow, value: parts.state.notices)
            .animation(look.motion.flow, value: parts.state.needsPermission)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                look.drawing.anyBackdrop(parts.flight.with { $0.isStill = isStill })
                    .ignoresSafeArea()
                    .accessibilityHidden(true)
            }
            .modifier(TitledBySystem(isTitled: look.titleBar == .system, openSettings: parts.actions.openSettings))
    }
}
