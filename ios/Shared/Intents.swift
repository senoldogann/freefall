import AppIntents

/// Starts listening. Runs behind whatever is open; only if iOS keeps the microphone shut does Freefall come forward.
///
/// It has to be a Live Activity intent as well: iOS ends an app that records in the background without showing one.
struct TalkIntent: AudioRecordingIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'a söyle"
    static let description = IntentDescription("Dinlemeye başlar ve söylediğini telefonda yapar.")
    static let supportedModes: IntentModes = [.background, .foreground(.dynamic)]

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        do {
            try await Assistant.shared.listen()
        } catch Ear.Failure.closed {
            try await continueInForeground(alwaysConfirm: false)
            try await Assistant.shared.listen()
        }
        #endif
        return .result()
    }
}

/// The stop button in the Dynamic Island.
struct StopIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'ı durdur"
    static let isDiscoverable = false

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        Assistant.shared.stop()
        #endif
        return .result()
    }
}

/// Yes or no to a step that cannot be undone, from the Dynamic Island or the lock screen.
struct ConsentIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'a cevap ver"
    static let isDiscoverable = false

    @Parameter(title: "İzin ver")
    var isGiven: Bool

    init() {}

    init(isGiven: Bool) { self.isGiven = isGiven }

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        Assistant.shared.answer(isGiven)
        #endif
        return .result()
    }
}
