/// How long the app stays in front after a button of the phone brought it there. It has nothing to show: the owner wants to
/// go on with what he was doing, and iOS ends an app that Camera Control opened when it stays for 10 seconds without a
/// picture from the camera.
public enum Visit {
    public enum Step: Equatable, Sendable {
        case stay
        /// The Mac knows which app was there before and can bring it back.
        case askMac
        /// The home screen is as far as an app gets by itself.
        case goHome
    }

    /// Whatever happens, the visit ends here.
    static let longest = Duration.seconds(6)
    /// What the Mac gets for bringing back the other app, even if the two have to find each other first.
    static let patience = Duration.seconds(3)
    /// The Mac may be in the middle of something, and iOS may drop a switch that comes too early.
    static let beforeTryingAgain = Duration.milliseconds(700)
    /// An app that came to the front longer ago than this was opened by the owner. iOS passes a press on a moment after it
    /// has opened the app.
    static let arrival = Duration.seconds(2)
    /// Nobody has said anything that fast.
    static let onePress = Duration.milliseconds(1_500)

    /// What to do after `time` in front. `isReady`: the microphone is open, or there is nothing left to listen to.
    /// `sinceTried`: how long ago the app last tried to leave, in whichever way.
    public static func step(after time: Duration, isReady: Bool, hasMac: Bool, sinceTried: Duration?) -> Step {
        if let sinceTried, sinceTried < beforeTryingAgain { return .stay }
        if time >= longest || (isReady && time >= patience) { return .goHome }
        return isReady && hasMac ? .askMac : .stay
    }

    /// Whether the press opened the app, which had been in front for `time` by then, if it was in front at all. If the
    /// owner was in the app already, he stays there, and iOS does not mind either.
    public static func isOpened(inFrontFor time: Duration?) -> Bool {
        guard let time else { return true }
        return time < arrival
    }

    /// Whether this is the last press once more: from a locked phone it can come by two ways.
    public static func isSamePress(after time: Duration) -> Bool { time < onePress }
}
