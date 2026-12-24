import SwiftUI

@main
struct FreefallApp: App {
    @Environment(\.scenePhase) private var scenePhase

    init() { Assistant.shared.wake() }

    var body: some Scene {
        WindowGroup {
            HomeView(assistant: .shared)
                .task { await Assistant.shared.prepare() }
                .onOpenURL(perform: open)
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Assistant.shared.wake() }
        }
    }

    private func open(_ link: URL) {
        switch link.host() {
        case "talk": Task { try? await Assistant.shared.listen() }
        case "pair":
            if let key = field("key", of: link).flatMap(Key.init(hex:)) { Assistant.shared.meet(key) }
        #if DEBUG
        case "rehearse":
            guard let key = field("key", of: link).flatMap(Key.init(hex:)), let words = field("words", of: link) else { return }
            Assistant.shared.rehearse(words, for: key)
        #endif
        default: break
        }
    }

    private func field(_ name: String, of link: URL) -> String? {
        URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == name }?.value
    }
}
