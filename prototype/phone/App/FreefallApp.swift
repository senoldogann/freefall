import SwiftUI

/// Placeholder for the owner's side (voice, status, settings). The agent itself lives in the runner.
@main
struct FreefallApp: App {
    var body: some Scene {
        WindowGroup { ContentUnavailableView("Freefall", systemImage: "figure.fall") }
    }
}
