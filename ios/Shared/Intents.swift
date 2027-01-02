import AlarmKit
import AppIntents

/// Starts listening. Runs behind whatever is open; only if iOS keeps the microphone shut does Freefall come forward. It runs
/// on a locked phone, too, for whoever holds it; the assistant decides what it does for him then.
///
/// It has to be a Live Activity intent as well: iOS ends an app that records in the background without showing one, and
/// also one whose recording intent returns with an open audio session and no Live Activity.
struct TalkIntent: AudioRecordingIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'a söyle"
    static let description = IntentDescription("Dinlemeye başlar ve söylediğini telefonda yapar.")
    static let supportedModes: IntentModes = [.background, .foreground(.dynamic)]
    /// The widgets know this intent for their button only. If iOS ran it there, nothing would happen and it would call that
    /// a success.
    static let allowedExecutionTargets: IntentExecutionTargets = .main

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        try await listen { try await Assistant.shared.pressBehindOthers() }
        #endif
        return .result()
    }
}

/// The same for a phrase that iOS listens for ("Vokal Kestirmeler"). iOS does not tell an intent who started it, and it hears the phrase in other
/// talk, too, so whoever chooses this one has it looked at first whether he meant us, and can switch it off in the app.
struct CallIntent: AudioRecordingIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'a seslen"
    static let description = IntentDescription("Bir sözle çağırmak için. Söylenen Freefall'a değilse sessiz kalır.")
    static let supportedModes: IntentModes = [.background, .foreground(.dynamic)]
    static let allowedExecutionTargets: IntentExecutionTargets = .main

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        guard Assistant.shared.hearsPhrase else { return .result() }
        let begins = Assistant.shared.press == .begin
        do {
            try await Assistant.shared.pressBehindOthers()
        } catch Ear.Failure.busy, Ear.Failure.notAllowed {
            // in the middle of a call he speaks to somebody else, and without the microphone he does not want to be heard
            Assistant.shared.leaveAlone()
            return .result()
        } catch {
            try await listen { throw error }
        }
        if begins { Assistant.shared.wasCalledByPhrase() }
        #endif
        return .result()
    }
}

#if FREEFALL_APP
private extension AppIntent {
    /// Behind whatever is open, and only if iOS keeps the microphone shut in front.
    @MainActor
    func listen(_ begin: () async throws -> Void) async throws {
        do {
            do {
                try await begin()
            } catch Ear.Failure.closed {
                await Assistant.shared.hasLookedBehind()
                try await continueInForeground(alwaysConfirm: false)
                try await Assistant.shared.visitor.press(on: "a button, in front")
            }
        } catch {
            Assistant.shared.tellWhyNot(error)
            throw error
        }
    }
}
#endif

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
    /// Whoever holds the locked phone sees the question, too.
    static let authenticationPolicy: IntentAuthenticationPolicy = .requiresAuthentication

    @Parameter(title: "İzin ver")
    var isGiven: Bool

    /// The question under which the button stood.
    @Parameter(title: "Soru")
    var question: String

    /// Whose question it was. Another request may ask the same in the same words.
    @Parameter(title: "İstek")
    var request: String

    init() {}

    init(isGiven: Bool, to question: String, of request: String) {
        self.isGiven = isGiven
        self.question = question
        self.request = request
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        #if FREEFALL_APP
        Assistant.shared.answer(isGiven, to: question, of: request)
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
        case .stop:
            // snoozed and then stopped, an alarm for every morning is over for today: `cancel` would delete the other mornings, too
            let comesAgain = try AlarmManager.shared.alarms.first { $0.id == id }?.schedule?.comesAgain ?? false
            if comesAgain { try AlarmManager.shared.stop(id: id) } else { try AlarmManager.shared.cancel(id: id) }
        }
        return .result()
    }
}

extension AlarmKit.Alarm.Schedule {
    /// Whether it rings on other days, too.
    var comesAgain: Bool {
        guard case let .relative(relative) = self, case .weekly = relative.repeats else { return false }
        return true
    }
}
