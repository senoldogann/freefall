import SwiftUI

/// The ready-made parts of the main screen. A look places every one of them; each knows by itself when it has something to
/// show, takes its colours, letters and corners from the look, and comes and goes the way the look moves.
@MainActor
public struct HomeParts {
    public let state: HomeState
    let level: @MainActor () -> Double
    let actions: HomeActions
    /// What came of the last request. Nil while there is nothing or something is going on.
    let answer: Answer?
    /// Whether the owner has unfolded a long answer. The stage is small then and stands above it.
    public let isUnfolded: Bool
    let unfold: (Bool) -> Void

    /// What a look may decide its arrangement by. The voice level is not in it: only the stage follows that.
    public var flight: Flight { state.flight }

    /// The talk button. It takes the size it is given.
    public var stage: some View { StageButton(flight: flight, level: level, talk: actions.talk).placed(.stage) }

    /// How high the stage is above an answer that is unfolded.
    static let smallStage: CGFloat = 88

    /// What is going on and what was said, while nothing is asked, with the steps of a longer job below. Of a long
    /// answer there is only its first sentence, until it is unfolded: then it may be several screens long. Follows `multilineTextAlignment`.
    public var words: some View {
        AboveSteps(steps: state.steps, isShown: flight.inquiry == nil) { Words(flight: flight, answer: answer, isUnfolded: isUnfolded) { unfold(true) } }
            // VoiceOver begins with what came of it
            .accessibilitySortPriority(answer == nil ? 0 : 1)
            .besideStage()
    }

    /// What stands there in the largest letters. A look may set it smaller the longer it is.
    public var spoken: String { answer.map { isUnfolded ? $0.unfolded?.headline ?? $0.essence : $0.essence } ?? flight.heard }

    /// Takes the place of the words while the owner has to decide. Follows `multilineTextAlignment`.
    public var question: some View { AboveSteps(steps: state.steps, isShown: flight.inquiry != nil) { QuestionCard(inquiry: flight.inquiry) }.besideStage() }

    /// What the owner should know right now: that the Mac is missing, that its sign-in ends, that nothing is asked for a while.
    /// There may be several, at any moment, or none. Follows `multilineTextAlignment`.
    public var notices: some View { Notices(notices: state.notices, endFullTrust: actions.endFullTrust, putAway: actions.putAway).besideStage() }

    /// Asks once for what iOS wants to be asked.
    public var permission: some View { PermissionCard(isShown: isAskingForPermission, allow: actions.allow).besideStage() }

    /// Whether `permission` is there. Its button has to be seen without scrolling, also on a smaller iPhone.
    public var isAskingForPermission: Bool { state.needsPermission && !flight.phase.isBusy }

    /// What one could ask, with one tap, as long as nothing was asked yet.
    @ViewBuilder
    public func ideas(_ style: IdeaStyle) -> some View { if hasIdeas { Ideas(style: style, ask: actions.ask).besideStage() } }

    /// Whether `ideas` has something to show.
    public var hasIdeas: Bool { !state.hasPast && !flight.phase.isBusy && !isUnfolded }

    /// Text field, stop, or yes and no. Under an answer also what can be done with it, and a second talk button, because the first one shows
    /// what came of it then, and no microphone.
    public var controls: some View { ControlBar(tray: state.tray, flight: flight, actions: actions, answer: openAnswer, isListeningOn: state.isListeningOn).placed(.controls).besideStage() }

    /// "Açtım." nobody wants to copy, and what went wrong neither.
    private var openAnswer: OpenAnswer? {
        guard isUnfolded || (flight.phase == .landed && (state.hasPlaces || flight.status.count > 40)) else { return nil }
        return OpenAnswer(text: flight.status, isRead: state.isReading, hasPlaces: state.hasPlaces, fold: isUnfolded ? { unfold(false) } : nil)
    }

    /// Whether there is more of the answer than its first sentence. It begins at the left then, whatever the look does with short ones.
    var isLong: Bool { answer?.unfolded != nil }

    /// "Freefall". Only for a look with `TitleBar.own`.
    public var wordmark: some View { Wordmark().placed(.wordmark).besideStage() }

    /// What was asked before, and the settings. Only for a look with `TitleBar.own`.
    public var corner: some View {
        HStack(spacing: 10) {
            CornerButton(label: HistoryLabel(), name: HistoryLabel.name, open: actions.openHistory).placed(.history)
            CornerButton(label: SettingsLabel(), name: SettingsLabel.name, open: actions.openSettings).placed(.settings)
        }
        .besideStage()
    }
}

/// How a look shows what one could ask.
public enum IdeaStyle: Hashable, Sendable {
    /// Lines of text between hairlines.
    case lines
    /// A card for each.
    case cards
    /// Cards next to each other, to be pushed sideways. They run on to the edge of `Scrolling`, so the margins of the screen
    /// belong inside it.
    case strip
}

/// The parts by name, so that a test can see whether a look has forgotten one.
public enum HomePart: Hashable, Sendable {
    case add, preview, field, choice
    case stage, words, steps, question, notices, permission, ideas, controls, answerKeys, wordmark, history, settings
}

/// Where the parts are that a look has placed.
public struct PlacedParts: PreferenceKey {
    public static let defaultValue: [HomePart: [Anchor<CGRect>]] = [:]

    public static func reduce(value: inout [HomePart: [Anchor<CGRect>]], nextValue: () -> [HomePart: [Anchor<CGRect>]]) {
        value.merge(nextValue()) { $0 + $1 }
    }
}

extension View {
    /// Next to what is placed inside of it.
    func placed(_ part: HomePart) -> some View { transformAnchorPreference(key: PlacedParts.self, value: .bounds) { $0[part, default: []].append($1) } }

    /// Lets a part come and go the way the look moves.
    func entering(_ kind: KeyPath<Motion, Entrance>) -> some View { modifier(EnteringByLook(kind: kind)) }
}

extension EnvironmentValues {
    /// Whether a picture shows nothing but the stage of a look on its ground.
    @Entry var isStageOnly = false
}

extension View {
    /// For everything but the stage. It keeps its place when it is not seen, so that the stage does, too.
    func besideStage() -> some View { modifier(BesideStage()) }
}

private struct BesideStage: ViewModifier {
    @Environment(\.isStageOnly) private var isStageOnly

    func body(content: Content) -> some View { content.opacity(isStageOnly ? 0 : 1) }
}

private struct EnteringByLook: ViewModifier {
    let kind: KeyPath<Motion, Entrance>
    @Environment(\.look) private var look

    func body(content: Content) -> some View { content.transition(Entering(entrance: look.motion[keyPath: kind])) }
}
