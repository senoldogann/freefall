/// What a press on a button of the phone means: the first one begins to listen, the next one ends the sentence. Whoever presses again before he has
/// said anything did not see that it listens, and it begins anew.
public enum Press: Equatable, Sendable {
    case begin
    case end
    /// It belongs to what has just happened. One press can come by two ways, a hand can touch two buttons at once, and
    /// silence can end a sentence a moment before the press that was to do so, which must not cancel the request.
    case nothing

    /// Nobody has said anything or changed his mind that fast.
    static let soon = Duration.seconds(1)

    /// `time`: since the app last began or ceased to listen. `hasWords`: whether it understood anything then.
    public static func meaning(isListening: Bool, hasWords: Bool, after time: Duration) -> Press {
        if time < soon, isListening != hasWords { return .nothing }
        return isListening && hasWords ? .end : .begin
    }
}
