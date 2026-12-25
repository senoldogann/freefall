import AppIntents

/// A press on Camera Control. iOS lets the owner choose an app for it only if this intent is in the app and in its capture
/// extension, and each of them may have one such intent. On an unlocked phone the app comes to the front and gets it; on a
/// locked one the extension does, which has nothing to do but to call the app.
struct CameraPressIntent: CameraCaptureIntent {
    typealias AppContext = Never

    static let title: LocalizedStringResource = "Kamera Denetimi ile söyle"
    static let description = IntentDescription("Kamera Denetimi'ne basınca dinlemeye başlar.")

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        await Assistant.shared.visitor.press(on: "Camera Control")
        #endif
        return .result()
    }
}
