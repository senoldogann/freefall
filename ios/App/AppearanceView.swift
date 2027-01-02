import Looks
import SwiftUI

/// Fills the page "Görünüm" of the package, with what only the app can do: keep the choice, and change the icon on the home screen.
struct AppearanceView: View {
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @AppStorage(Taste.familyKey) private var family: Family?
    @AppStorage(Taste.sizeKey) private var size = TextSize.system
    @AppStorage(ChatTextSize.key) private var chatSize = ChatTextSize.usual
    @AppStorage("iconFollowsLook") private var iconFollowsLook = false
    @State private var browsing = Browsing.start(at: Taste.stored(in: .standard).look)
    @State private var icon = Self.iconInUse
    @State private var problem: String?
    @State private var phoneScheme = Self.schemeOfPhone
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.colorScheme) private var shown

    var body: some View {
        AppearanceScreen(state: state, actions: actions)
            .navigationDestination(for: AppearancePlace.self) { place in
                switch place {
                case .family: FamilyScreen(taste: taste, choose: actions.setFamily)
                case .size: SizeScreen(size: size, chats: chatSize, choose: actions.setSize, chooseForChats: { chatSize = $0 })
                case .icon: IconScreen(looks: Look.all, icon: iconState, choose: actions.setIcon, setFollowsLook: actions.setIconFollowsLook)
                }
            }
            // the phone may turn dark while the page is open, and does not say so to a window that is told what to be
            .onChange(of: scenePhase) { phoneScheme = Self.schemeOfPhone }
            .onChange(of: shown) { phoneScheme = Self.schemeOfPhone }
            .alert(localized("Simge değişmedi"), isPresented: .constant(problem != nil), presenting: problem) { _ in
                Button(localized("Tamam")) { problem = nil }
            } message: { Text($0) }
    }

    private var taste: Taste { Taste(look: look, family: family, size: size) }
    private var iconState: IconState { IconState(current: icon, followsLook: iconFollowsLook) }

    private var state: AppearanceState {
        AppearanceState(
            looks: Look.all, taste: taste, browsing: browsing, phoneScheme: phoneScheme,
            icon: UIApplication.shared.supportsAlternateIcons ? iconState : nil
        )
    }

    private var actions: AppearanceActions {
        AppearanceActions(
            browse: { browsing = $0 },
            use: { new in
                look = new.id
                if iconFollowsLook { changeIcon(to: new) }
            },
            setFamily: { family = $0 },
            setSize: { size = $0 },
            setIcon: { new in
                iconFollowsLook = false
                changeIcon(to: new)
            },
            setIconFollowsLook: { follows in
                iconFollowsLook = follows
                if follows { changeIcon(to: .named(look)) }
            }
        )
    }

    private func changeIcon(to new: Look) {
        guard UIApplication.shared.supportsAlternateIcons, UIApplication.shared.alternateIconName != new.iconName else { return }
        Task {
            do {
                try await UIApplication.shared.setAlternateIconName(new.iconName)
            } catch {
                problem = error.localizedDescription
            }
            icon = Self.iconInUse
        }
    }

    private static var iconInUse: Look.ID {
        let name = UIApplication.shared.alternateIconName
        return Look.all.first { $0.iconName == name }?.id ?? Look.altimeter.id
    }

    /// That of the phone itself: the windows are told to be dark or light by the look that is worn (`InStep`).
    private static var schemeOfPhone: ColorScheme {
        let scene = UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first
        return scene?.traitCollection.userInterfaceStyle == .dark ? .dark : .light
    }
}
