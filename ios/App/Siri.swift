import AppIntents
import Looks
import Reflex

/// What is to be done, said to Siri. It goes the way of a typed request, with the app behind whatever is open. The phrase holds no words of
/// his own (`research_notes/2026-12-30-siri.md`), so Siri asks for them. It runs on a locked phone, too, for whoever holds it: `SiriDoor`
/// decides what is done for him then. It is a Live Activity intent, or no island could begin behind other apps.
struct TellIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "Freefall'a iş ver"
    static let description = IntentDescription("Ne yapılacağını Siri'ye söylersin, Freefall açılmadan yapar.")
    static let supportedModes: IntentModes = .background
    static let allowedExecutionTargets: IntentExecutionTargets = .main

    @Parameter(title: "İstek", requestValueDialog: "Ne yapayım?")
    var text: String

    @MainActor
    func perform() async throws -> some IntentResult & ProvidesDialog {
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { throw $text.needsValueError("Ne yapayım?") }
        let reply = await Assistant.shared.askForSiri(words)
        return .result(dialog: "\(reply.words)")
    }
}

/// What Siri says.
enum SiriReply: Equatable {
    /// Nothing was started.
    case busy, locked
    case answered(String)
    /// The owner has to say yes or no, or to do something, before it goes on.
    case asks(String)
    /// It takes longer, and the island tells the rest.
    case underway
    case stopped

    var words: String {
        switch self {
        case let .answered(words), let .asks(words): words
        case .busy: localized("Şu an başka bir işteyim. Bitince yeniden söyle.")
        case .locked: localized("Telefon kilitli. Kilidini açıp yeniden söyle.")
        case .underway: localized("Yapıyorum.")
        case .stopped: localized("Durdurdum.")
        }
    }
}

/// Whether what Siri was told may be started.
struct SiriDoor {
    let phase: Phase
    /// Whoever holds a locked phone may be somebody else, and Siri listens to him, too.
    let isLocked: Bool
    let trust: Trust
    /// What the phone would do by itself for these words.
    let order: Order?

    /// Nil: it may.
    var refusal: SiriReply? {
        if isLocked, !trust.lets(order) { return .locked }
        return phase.isBusy ? .busy : nil
    }
}

/// Siri waits a while for what comes of a request. Whatever it is told in that time Freefall does not say as well.
@MainActor
final class SiriWait {
    private var waiting: CheckedContinuation<SiriReply, Never>?
    private var limit: Task<Void, Never>?

    var isWaiting: Bool { waiting != nil }

    /// What it is told first, and `.underway` after `patience`. Nothing that `begin` itself brings about counts.
    func reply(for patience: Duration, after begin: @MainActor () -> Void) async -> SiriReply {
        tell(.underway)
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                begin()
                waiting = continuation
                limit = Task {
                    try? await Task.sleep(for: patience)
                    if !Task.isCancelled { tell(.underway) }
                }
            }
        } onCancel: {
            // nobody hears Siri any more, so Freefall says it
            Task { @MainActor in self.tell(.underway) }
        }
    }

    /// False: Siri does not wait, and it is for Freefall to say.
    @discardableResult
    func tell(_ reply: @autoclosure () -> SiriReply) -> Bool {
        guard let waiting else { return false }
        self.waiting = nil
        limit?.cancel()
        waiting.resume(returning: reply())
        return true
    }
}
