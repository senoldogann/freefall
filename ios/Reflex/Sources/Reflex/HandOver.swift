/// The numbers of a sentence at the moment it is handed over, counted before any pause is changed on their say-so.
/// All times are milliseconds from the hand-over: before it negative, after it positive. The app passes times, nothing else.
public struct HandOver: Sendable {
    /// When a voice was heard, from the first loud moment to the last, one pair for each stretch of it.
    var voice: [(from: Int, to: Int)]
    /// When the written words last changed, if they ever did.
    var lastWord: Int?
    /// When a voice was next heard after the hand-over, if one was heard at all.
    var nextVoice: Int?

    public init(voice: [(from: Int, to: Int)], lastWord: Int?, nextVoice: Int?) {
        (self.voice, self.lastWord, self.nextVoice) = (voice, lastWord, nextVoice)
    }

    /// Voice in the last two seconds that no new word followed: a voice still holding the turn when it was taken away.
    static let countedBack = 2_000
    /// A voice again sooner than this may be the same thought, cut off. Later says nothing, so it is left out.
    static let soonAgain = 3_000

    public var voiced: Int {
        let from = max(-Self.countedBack, lastWord ?? -Self.countedBack)
        var total = 0
        var coveredTo = from
        for stretch in voice.sorted(by: { $0.from < $1.from }) {
            let start = max(stretch.from, from, coveredTo)
            let end = min(stretch.to, 0)
            if end > start { total += end - start; coveredTo = end }
        }
        return total
    }

    /// From the last change of the words to the last voice, signed. Positive: voice ran on past the words, or noise did.
    /// Negative is the ordinary lag of the words behind the voice. Nothing heard, or no word ever: no number, not zero.
    public var trail: Int? {
        guard let lastWord, let last = voice.filter({ $0.from <= 0 }).map({ min($0.to, 0) }).max() else { return nil }
        return last - lastWord
    }

    /// From the hand-over to the next voice, only while it is soon enough to mean the thought went on.
    public var again: Int? {
        guard let nextVoice, (0..<Self.soonAgain).contains(nextVoice) else { return nil }
        return nextVoice
    }
}
