import Looks
import SwiftUI

/// What the owner chose, for what has no view to ask: the Dynamic Island and the alarms.
enum Wardrobe {
    private static let isDarkKey = "isDark"

    static var outfit: Outfit {
        let taste = Taste.stored(in: .standard)
        return Outfit(look: taste.look, family: taste.family, isDark: UserDefaults.standard.object(forKey: isDarkKey) as? Bool ?? true)
    }

    /// Kept, because the app is often started behind another one, where it has no screen that would say so.
    static func remember(isDark: Bool) { UserDefaults.standard.set(isDark, forKey: isDarkKey) }
}

/// Puts the choice of the owner on everything inside. A sheet needs it again.
struct Dressed: ViewModifier {
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @AppStorage(Taste.familyKey) private var family: Family?
    @AppStorage(Taste.sizeKey) private var size = TextSize.system

    func body(content: Content) -> some View { content.wearing(Taste(look: look, family: family, size: size)) }
}

/// Keeps the Dynamic Island and the bar at the top of the phone in step with what the app wears.
struct InStep: ViewModifier {
    /// Overrules light and dark, for tests.
    let scheme: ColorScheme?
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @AppStorage(Taste.familyKey) private var family: Family?
    @Environment(\.colorScheme) private var shown
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content
            .preferredColorScheme(scheme ?? Look.named(look).scheme)
            .onChange(of: Seen(look: look, family: family, isDark: shown == .dark, isVisible: scenePhase != .background), initial: true) { _, seen in
                // on its way to the background iOS shows the app once in light and once in dark, to take pictures of it
                guard seen.isVisible else { return }
                Wardrobe.remember(isDark: seen.isDark)
                Assistant.shared.changeOutfit()
            }
    }

    private struct Seen: Equatable {
        let look: Look.ID
        let family: Family?
        let isDark: Bool
        let isVisible: Bool
    }
}
