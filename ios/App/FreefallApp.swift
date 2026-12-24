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
            let fields = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems
            if let key = fields?.first(where: { $0.name == "key" })?.value.flatMap(Key.init(hex:)) { Assistant.shared.meet(key) }
        default: break
        }
    }
}
