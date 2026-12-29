/// What became of the sound of one sentence on its way to the recognizer. Numbers only, never a word: when nothing was understood, they tell
/// whether nobody spoke, the sound was lost on the way, or the recognizer had it and said nothing.
public struct Hearing: Equatable, Sendable {
    /// How long somebody listened, and how much of it was as loud as a voice, in milliseconds.
    public let listened, loud: Double
    /// Pieces of sound that reached the recognizer, those that could not be made ready for it, and how often it answered.
    public let given, lost, answers: Int

    public static let silence = Hearing(listened: 0, loud: 0, given: 0, lost: 0, answers: 0)
    /// The phone taps his finger when the microphone opens, and the microphone hears that tap.
    static let tap = 500.0

    public init(listened: Double, loud: Double, given: Int, lost: Int, answers: Int) {
        (self.listened, self.loud, self.given, self.lost, self.answers) = (listened, loud, given, lost, answers)
    }

    /// One more piece of sound, whether it was loud, and what became of it.
    public func with(milliseconds: Double, isLoud: Bool, given: Int, isLost: Bool) -> Hearing {
        let counts = isLoud && listened >= Self.tap
        return Hearing(listened: listened + milliseconds, loud: loud + (counts ? milliseconds : 0), given: self.given + given, lost: lost + (isLost ? 1 : 0), answers: answers)
    }

    public func withAnswer() -> Hearing { Hearing(listened: listened, loud: loud, given: given, lost: lost, answers: answers + 1) }

    public var note: String { "listened=\(Int(listened)) loud=\(Int(loud)) given=\(given) lost=\(lost) answers=\(answers)" }
}
