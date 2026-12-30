#if SIDE_BUTTON
import AppIntents

/// The side button held down, instead of Siri. Apple allows it in Japan only, so this is in the app only when it is built from
/// side-button.yml, to see whether iOS offers the switch here (docs/proofs.md, T3).
@AppIntent(schema: .assistant.activate)
struct SideButtonIntent: AppIntent {
    static let supportedModes: IntentModes = .foreground

    @MainActor
    func perform() async throws -> some IntentResult {
        try await Assistant.shared.visitor.press(on: "the side button")
        return .result()
    }
}
#endif
