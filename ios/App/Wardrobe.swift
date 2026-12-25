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

/// Keeps what iOS draws in step with what the app wears: the Dynamic Island, and the clock, alerts and keyboard in light or
/// dark.
struct InStep: ViewModifier {
    /// Overrules light and dark, for tests.
    let scheme: ColorScheme?
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @AppStorage(Taste.familyKey) private var family: Family?
    @Environment(\.colorScheme) private var shown
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content
            // asked again when the app comes forward, because at first there may be no window yet
            .onChange(of: Wish(scheme: scheme ?? Look.named(look).scheme, scenePhase: scenePhase), initial: true) { _, wish in Self.turn(wish.scheme) }
            .onChange(of: Seen(look: look, family: family, isDark: shown == .dark, isVisible: scenePhase != .background), initial: true) { _, seen in
                // on its way to the background iOS shows the app once in light and once in dark, to take pictures of it
                guard seen.isVisible else { return }
                Wardrobe.remember(isDark: seen.isDark)
                Assistant.shared.changeOutfit()
            }
    }

    /// Nil leaves it to the phone. SwiftUI's `preferredColorScheme` does not find back from dark to that before the next start
    /// of the app (gist.github.com/chockenberry/a2a23a12604e333b1c2a8b71e7a24155), so the windows are told directly.
    private static func turn(_ scheme: ColorScheme?) {
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            for window in scene.windows { window.overrideUserInterfaceStyle = UIUserInterfaceStyle(scheme) }
        }
    }

    private struct Wish: Equatable {
        let scheme: ColorScheme?
        let scenePhase: ScenePhase
    }

    private struct Seen: Equatable {
        let look: Look.ID
        let family: Family?
        let isDark: Bool
        let isVisible: Bool
    }
}
