/// What is known of a sentence while it is being said, and whether it is over.
public struct Ending: Sendable {
    /// Nothing was understood so far.
    var isEmpty: Bool
    /// The request makes sense in every word.
    var isClear: Bool
    /// Since the last new word was written down.
    var sinceWord: Duration
    /// Since a voice was last heard.
    var sinceVoice: Duration
    /// It is quiet at this very moment.
    var isQuiet: Bool
    /// How long he has to begin.
    var patience: Duration

    public init(isEmpty: Bool, isClear: Bool, sinceWord: Duration, sinceVoice: Duration, isQuiet: Bool, patience: Duration) {
        (self.isEmpty, self.isClear, self.sinceWord, self.sinceVoice, self.isQuiet, self.patience) = (isEmpty, isClear, sinceWord, sinceVoice, isQuiet, patience)
    }

    /// Whoever was called and hears nothing waits this long.
    public static let patience = Duration.seconds(8)
    /// A request that makes sense in every word is complete; nobody has to wait whether more comes.
    static let shortPause = Duration.milliseconds(400)
    /// The words follow the voice, and the last ones sometimes change once more.
    static let timeToCorrect = Duration.milliseconds(120)
    /// Any other sentence is over when nothing new was understood for this long and it is quiet.
    static let pause = Duration.seconds(1)
    /// Where it is so loud that it never counts as quiet, the last word tells it.
    static let mostWithoutNews = Duration.seconds(2)

    /// Silence shows it first, but not where it is loud. The words come in steps of up to half a second and the level drops
    /// between two syllables, so a short step without a word says nothing, not even about a request that is clear: more may be
    /// on its way, as in "yarın hava nasıl olursa olsun koşuya çıkacağım".
    public var isOver: Bool {
        // the first word is written down some tenths of a second after the voice
        if isEmpty { return sinceWord > patience && sinceVoice > Self.pause || sinceWord > patience + Self.mostWithoutNews }
        if isClear, sinceVoice > Self.shortPause, sinceWord > Self.timeToCorrect { return true }
        return isQuiet && sinceWord > Self.pause || sinceWord > Self.mostWithoutNews
    }
}
