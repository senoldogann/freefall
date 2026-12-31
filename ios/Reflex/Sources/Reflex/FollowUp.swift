import Foundation

/// After every request Freefall goes on listening for half a minute, so that the next one needs no call: he goes on talking, about the same thing or
/// about another, and without a word it ends by itself.
public struct FollowUp: Equatable, Sendable {
    /// He lets it. In a room full of people it hears all of them.
    var isWanted: Bool
    /// He said it, and did not write it or plan it long ago. Whoever writes may not want to be heard.
    var wasSpoken: Bool
    /// How often he has gone on without a call since the last one, and how many of the last ones came to nothing or were not said to us. A television
    /// would otherwise be answered again and again.
    var count: Int
    var inVain: Int
    /// A job goes on, or is waiting for him.
    var hasJob: Bool
    /// Whoever speaks to a locked phone may be somebody else.
    var isLocked: Bool
    /// Whether what he said was meant for us only the Mac can have judged, and without that a television would set the alarms.
    var isJudgeThere: Bool
    /// Music or a video, perhaps what he has just asked for: its words are not his, and it would become quieter under an open microphone.
    var isOtherSoundPlaying: Bool

    public init(isWanted: Bool, wasSpoken: Bool, count: Int, inVain: Int, hasJob: Bool, isLocked: Bool, isJudgeThere: Bool, isOtherSoundPlaying: Bool) {
        (self.isWanted, self.wasSpoken, self.count, self.inVain) = (isWanted, wasSpoken, count, inVain)
        (self.hasJob, self.isLocked, self.isJudgeThere, self.isOtherSoundPlaying) = (hasJob, isLocked, isJudgeThere, isOtherSoundPlaying)
    }

    /// After so many he calls again.
    static let most = 20
    static let mostInVain = 3

    public var isDue: Bool { wasSpoken && count < Self.most && inVain < Self.mostInVain && isJudgeThere && mayStay }

    /// Whether the microphone may stay open that was opened for it. The line to whoever judges may break and be back before he speaks.
    public var mayStay: Bool { isWanted && !hasJob && !isLocked && !isOtherSoundPlaying }

    /// How long he has to begin (his wish, 2026-12-31). Alexa waits five seconds and Google eight.
    public static let patience = Duration.seconds(30)
    /// So long he has at least after what may have been his call.
    static let afterACall = Duration.seconds(8)
    /// For less nobody opens the microphone.
    static let leastPatience = Duration.seconds(2)

    /// How long he still has after something that came to nothing. What others say in the room does not make it longer, or it would never end.
    /// `passed`: since the last answer that was his. Nil: his time is over.
    public static func left(after passed: Duration, said: String) -> Duration? {
        let left = max(patience - passed, mayBeCall(said) ? afterACall : .zero)
        return left < leastPatience ? nil : left
    }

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

    /// With these he wants no more to be listened to.
    private static let ends: Set<String> = ["dur", "dinleme", "beni dinleme", "artık dinleme", "dinlemeyi bırak", "dinlemeyi kes", "mikrofonu kapat", "sus"]

    public static func isFarewell(_ said: String) -> Bool {
        let words = said.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter }.map(String.init)
        return !words.isEmpty && words.allSatisfy(farewells.contains) || ends.contains(words.joined(separator: " "))
    }
}
