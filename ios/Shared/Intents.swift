import AlarmKit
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

/// The buttons of a running timer.
struct TimerIntent: LiveActivityIntent {
    enum Action: String, AppEnum {
        case pause, resume, stop

        static let typeDisplayRepresentation: TypeDisplayRepresentation = "Sayaç"
        static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.pause: "Duraklat", .resume: "Devam et", .stop: "Durdur"]
    }

    static let title: LocalizedStringResource = "Sayacı yönet"
    static let isDiscoverable = false

    @Parameter(title: "Sayaç")
    var timer: String

    @Parameter(title: "Ne yapılsın")
    var action: Action

    init() {}

    init(timer: UUID, action: Action) {
        self.timer = timer.uuidString
        self.action = action
    }

    func perform() async throws -> some IntentResult {
        guard let id = UUID(uuidString: timer) else { return .result() }
        switch action {
        case .pause: try AlarmManager.shared.pause(id: id)
        case .resume: try AlarmManager.shared.resume(id: id)
        case .stop: try AlarmManager.shared.cancel(id: id)
        }
        return .result()
    }
}
