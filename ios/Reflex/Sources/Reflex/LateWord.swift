/// A short word alone is written down only seconds later, unless somebody asks for it: "dur" after 0.9 instead of 5.8 s (Apple's dictation on a Mac,
/// 2026-12-31), and "geri al" took 5.5 s on the phone. Words in a sentence come by themselves.
public enum LateWord {
    /// A knock on the table is shorter than any word.
    static let shortest = Duration.milliseconds(150)
    /// By then a word mostly stands there.
    static let timeToWrite = Duration.milliseconds(600)
    /// A room that is never quiet has no words to give.
    static let most = 5

    /// How long ago somebody was last heard, `from` and `to`, and how long ago something was last written down. `asked`: how often this was asked for already
    /// while he is listened to.
    public static func isMissing(from: Duration, to: Duration, lastWord: Duration?, asked: Int) -> Bool {
        asked < most && from - to >= shortest && to > timeToWrite && lastWord.map { $0 > from } ?? true
    }
}
