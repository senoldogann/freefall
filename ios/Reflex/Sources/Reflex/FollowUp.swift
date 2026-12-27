import Foundation

/// After an answer Freefall goes on listening for a moment, so that the next request needs no call. iOS does not always hear the call a second
/// time (2026-12-27, research_notes/2026-12-26-apple.md).
public struct FollowUp: Equatable, Sendable {
    /// He said it, and did not write it or plan it long ago. Whoever writes may not want to be heard.
    var wasSpoken: Bool
    /// The request was a follow-up itself and nothing came of it. A television would otherwise be answered again and again.
    var wasInVain: Bool
    /// A job goes on, or is waiting for him.
    var hasJob: Bool
    /// Whoever speaks to a locked phone may be somebody else.
    var isLocked: Bool
    /// Music or a video, perhaps what he has just asked for: its words are not his, and it would become quieter under an open microphone.
    var isOtherSoundPlaying: Bool

    public init(wasSpoken: Bool, wasInVain: Bool, hasJob: Bool, isLocked: Bool, isOtherSoundPlaying: Bool) {
        (self.wasSpoken, self.wasInVain, self.hasJob, self.isLocked, self.isOtherSoundPlaying) = (wasSpoken, wasInVain, hasJob, isLocked, isOtherSoundPlaying)
    }

    public var isDue: Bool { wasSpoken && !wasInVain && !hasJob && !isLocked && !isOtherSoundPlaying }

    /// How long he has to begin. Alexa waits five seconds and Google eight; every second more is one in which others are heard.
    public static let patience = Duration.seconds(5)

    /// A press so soon after the first word is iOS that has heard him call, and that word was the call.
    public static let timeOfACall = Duration.milliseconds(1_500)

    /// Of these alone nobody makes a request. They end the conversation without an answer.
    private static let farewells: Set<String> = [
        "tamam", "tamamdır", "teşekkür", "teşekkürler", "ederim", "sağ", "ol", "sağol", "eyvallah", "yok", "hayır", "bu", "kadar", "yeter", "gerek", "çok",
    ]

    public static func isFarewell(_ said: String) -> Bool {
        let words = said.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter }.map(String.init)
        return !words.isEmpty && words.allSatisfy(farewells.contains)
    }
}
