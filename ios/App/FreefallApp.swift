import SwiftUI

@main
struct FreefallApp: App {
    @Environment(\.scenePhase) private var scenePhase

    init() { Assistant.shared.wake() }

    var body: some Scene {
        WindowGroup {
            HomeView(assistant: .shared)
                .task { await Assistant.shared.prepare() }
                .onOpenURL { link in
                    guard link.host() == "talk" else { return }
                    Task { try? await Assistant.shared.listen() }
                }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Assistant.shared.wake() }
        }
    }
}
