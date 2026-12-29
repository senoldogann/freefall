import Foundation

/// After an answer Freefall goes on listening for a moment, so that the next request needs no call. iOS does not always hear the call a second
/// time (2026-12-27, research_notes/2026-12-26-apple.md).
public struct FollowUp: Equatable, Sendable {
    /// He lets it. In a room full of people it hears all of them.
    var isWanted: Bool
    /// He said it, and did not write it or plan it long ago. Whoever writes may not want to be heard.
    var wasSpoken: Bool
    /// How often he has gone on without a call since the last one, and whether nothing came of it this time. A television would otherwise be answered
    /// again and again.
    var count: Int
    var wasInVain: Bool
    /// A job goes on, or is waiting for him.
    var hasJob: Bool
    /// Whoever speaks to a locked phone may be somebody else.
    var isLocked: Bool
    /// Whether what he said was meant for us only the Mac can have judged, and without that a television would set the alarms.
    var isJudgeThere: Bool
    /// Music or a video, perhaps what he has just asked for: its words are not his, and it would become quieter under an open microphone.
    var isOtherSoundPlaying: Bool

    public init(isWanted: Bool, wasSpoken: Bool, count: Int, wasInVain: Bool, hasJob: Bool, isLocked: Bool, isJudgeThere: Bool, isOtherSoundPlaying: Bool) {
        (self.isWanted, self.wasSpoken, self.count, self.wasInVain) = (isWanted, wasSpoken, count, wasInVain)
        (self.hasJob, self.isLocked, self.isJudgeThere, self.isOtherSoundPlaying) = (hasJob, isLocked, isJudgeThere, isOtherSoundPlaying)
    }

    /// After so many he calls again.
    static let most = 5

    public var isDue: Bool { isWanted && wasSpoken && count < Self.most && !(count > 0 && wasInVain) && !hasJob && !isLocked && isJudgeThere && !isOtherSoundPlaying }

    /// How long he has to begin. Alexa waits five seconds and Google eight; every second more is one in which others are heard.
    public static let patience = Duration.seconds(5)

    /// A press so soon after the first word is iOS that has heard him call, and that word was the call.
    static let timeOfACall = Duration.milliseconds(1_500)

    /// `time`: since the first word of `said`.
    public static func isCall(_ said: String, after time: Duration) -> Bool { time < timeOfACall && words(in: said) <= 2 }

    /// So few words that were not understood may have been his call: iOS writes "heyecan" for "hey ajan". A television says more at a time.
    public static func mayBeCall(_ said: String) -> Bool { (1...3).contains(words(in: said)) }

    private static func words(in said: String) -> Int { said.split(whereSeparator: \.isWhitespace).count }

    /// Of these alone nobody makes a request. They end the conversation without an answer.
    private static let farewells: Set<String> = [
        "tamam", "tamamdır", "teşekkür", "teşekkürler", "ederim", "sağ", "ol", "sağol", "eyvallah", "yok", "hayır", "bu", "kadar", "yeter", "gerek", "çok",
    ]

    public static func isFarewell(_ said: String) -> Bool {
        let words = said.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter }.map(String.init)
        return !words.isEmpty && words.allSatisfy(farewells.contains)
    }
}
