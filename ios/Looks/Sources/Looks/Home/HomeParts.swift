import SwiftUI

/// The ready-made parts of the main screen. A look places every one of them; each knows by itself when it has something to
/// show, takes its colours, letters and corners from the look, and comes and goes the way the look moves.
@MainActor
public struct HomeParts {
    public let state: HomeState
    let level: @MainActor () -> Double
    let actions: HomeActions
    let writing: WritingFocus

    /// What a look may decide its arrangement by. The voice level is not in it: only the stage follows that.
    public var flight: Flight { state.flight }

    /// The talk button. It takes the size it is given.
    public var stage: some View { StageButton(flight: flight, level: level, talk: actions.talk).placed(.stage) }

    /// What is going on and what was said, while nothing is asked, with the steps of a longer job below. An answer can take
    /// ten lines. Follows `multilineTextAlignment`.
    public var words: some View { AboveSteps(steps: state.steps, isShown: flight.inquiry == nil) { Words(flight: flight) }.besideStage() }

    /// Takes the place of the words while the owner has to decide. Follows `multilineTextAlignment`.
    public var question: some View { AboveSteps(steps: state.steps, isShown: flight.inquiry != nil) { QuestionCard(inquiry: flight.inquiry) }.besideStage() }

    /// What the owner should know right now: that the Mac is missing, that its sign-in ends, that nothing is asked for a while.
    /// There may be several, at any moment, or none. Follows `multilineTextAlignment`.
    public var notices: some View { Notices(notices: state.notices, endFullTrust: actions.endFullTrust, putAway: actions.putAway).besideStage() }

    /// Asks once for what iOS wants to be asked.
    public var permission: some View { PermissionCard(isShown: isAskingForPermission, allow: actions.allow).besideStage() }

    /// Whether `permission` is there. Its button has to be seen without scrolling, also on a smaller iPhone.
    public var isAskingForPermission: Bool { state.needsPermission && !flight.phase.isBusy }

    /// What was asked before, or what one could ask, to be asked with one tap.
    public func past(_ style: PastStyle) -> some View { PastList(requests: state.past, isShown: !flight.phase.isBusy, style: style, ask: actions.ask).besideStage() }

    /// Text field, stop, or yes and no.
    public var controls: some View { ControlBar(flight: flight, actions: actions, writing: writing).placed(.controls).besideStage() }

    /// "Freefall". Only for a look with `TitleBar.own`.
    public var wordmark: some View { Wordmark().placed(.wordmark).besideStage() }

    /// Only for a look with `TitleBar.own`.
    public var settings: some View { SettingsButton(open: actions.openSettings).placed(.settings).besideStage() }
}

public enum PastStyle: Hashable, Sendable {
    /// Lines of text between hairlines.
    case lines
    /// A card for each.
    case cards
    /// Cards next to each other, to be pushed sideways. They run on to the edge of `Scrolling`, so the margins of the screen
    /// belong inside it.
    case strip
    /// Only what was asked last. While there is nothing yet, an icon-first look shows its own signs instead of sentences.
    case history
}

/// The parts by name, so that a test can see whether a look has forgotten one.
public enum HomePart: Hashable, Sendable {
    case stage, words, steps, question, notices, permission, past, controls, wordmark, settings
}

/// Where the parts are that a look has placed.
public struct PlacedParts: PreferenceKey {
    public static let defaultValue: [HomePart: [Anchor<CGRect>]] = [:]

    public static func reduce(value: inout [HomePart: [Anchor<CGRect>]], nextValue: () -> [HomePart: [Anchor<CGRect>]]) {
        value.merge(nextValue()) { $0 + $1 }
    }
}

extension View {
    func placed(_ part: HomePart) -> some View { anchorPreference(key: PlacedParts.self, value: .bounds) { [part: [$0]] } }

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
