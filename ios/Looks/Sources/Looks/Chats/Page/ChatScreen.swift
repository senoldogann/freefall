import SwiftUI

/// The page of one chat in the look that is worn.
///
/// Three things on it change at their own pace, and each only works out its own part again: the entries (`ChatState`), the answer that is being written (`LiveText`)
/// and what he writes himself (`draft`).
public struct ChatScreen: View {
    private let state: ChatState
    private let live: LiveText
    private let last: LastAnswer
    private let composer: ComposerState
    @Binding private var draft: String
    private let flight: Flight
    private let level: @MainActor () -> Double
    private let actions: ChatActions
    private let unfolded: Set<ChatEntry.ID>
    @State private var opened: ChatPicture?
    @Environment(\.look) private var look
    @Environment(\.isBare) private var isBare
    @Environment(\.isStageOnly) private var isStageOnly

    /// `flight` is what the stage shows: it listens, or rests. `level` is how loud the owner speaks right now, 0...1, asked in every frame while listening.
    public init(
        state: ChatState, live: LiveText, last: LastAnswer, composer: ComposerState, draft: Binding<String>, flight: Flight, level: @escaping @MainActor () -> Double, actions: ChatActions
    ) {
        self.init(state: state, live: live, last: last, composer: composer, draft: draft, flight: flight, level: level, actions: actions, unfolded: [])
    }

    /// For a picture in which somebody has unfolded these entries.
    public init(unfolded: Set<ChatEntry.ID>, state: ChatState, composer: ComposerState, flight: Flight) {
        self.init(state: state, live: LiveText(), last: .plain, composer: composer, draft: .constant(""), flight: flight, level: { 0 }, actions: .none, unfolded: unfolded)
    }

    private init(
        state: ChatState, live: LiveText, last: LastAnswer, composer: ComposerState, draft: Binding<String>, flight: Flight, level: @escaping @MainActor () -> Double, actions: ChatActions, unfolded: Set<ChatEntry.ID>
    ) {
        (self.state, self.live, self.last, self.composer, self.flight, self.level, self.actions, self.unfolded) = (state, live, last, composer, flight, level, actions, unfolded)
        _draft = draft
    }

    private var isNew: Bool { state.standing == .new && state.entries.isEmpty }

    public var body: some View {
        Group {
            if isNew {
                NewChat(flight: flight, level: level, others: composer.others, actions: actions)
            } else {
                // a chat that is opened in the place of another one begins anew, at its own end
                ChatTimeline(state: state, live: live, last: last, unfolded: unfolded, actions: actions) { opened = $0 }.equatable().id(state.id)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .safeAreaBar(edge: .top, spacing: 0) {
            VStack(spacing: 0) {
                ChatTitle(title: state.title.isEmpty ? localized("Yeni sohbet") : state.title, standing: state.standing, helping: helping, hasPicture: state.hasPicture, actions: actions)
                    .anchorPreference(key: NewChatAnchors.self, value: .bounds) { NewChatAnchors(calm: [$0]) }
                    .opacity(isBare || isStageOnly ? 0 : 1)
                // on the page of a new chat it stands below the stage
                if !isNew, composer.others.asking > 0 { OthersLine(others: composer.others, open: actions.openOthers).transition(.opacity) }
            }
            .animation(look.motion.quick, value: composer.others)
            .background { if !isNew { ChatVeil(edge: .top) } }
        }
        .safeAreaBar(edge: .bottom, spacing: 0) { foot.opacity(isBare || isStageOnly ? 0 : 1).background { if !isNew { ChatVeil(edge: .bottom) } } }
        // the veils do it, the same in every look
        .scrollEdgeEffectHidden(true, for: .vertical)
        .backgroundPreferenceValue(NewChatAnchors.self) { anchors in
            if isNew {
                GeometryReader { area in
                    if let stage = anchors.stage {
                        Running(flight: flight, level: level, rate: look.motion.stageRate.inPhase(flight.phase)) {
                            look.drawing.anyAura($0, around: area[stage])
                        }
                    }
                    if look.drawing.calm > 0 {
                        ForEach(Array(anchors.calm.enumerated()), id: \.offset) { _, anchor in
                            NewChatCalm(strength: look.drawing.calm, place: area[anchor])
                        }
                    }
                }
                .ignoresSafeArea()
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
        }
        .background {
            Group {
                if isNew { look.drawing.anyBackdrop(flight) } else { ChatGround() }
            }
            .ignoresSafeArea()
            .accessibilityHidden(true)
        }
        .animation(look.motion.flow, value: isNew)
        .opensPictures($opened, load: actions.picture)
        .chatSized()
    }

    private var foot: some View {
        VStack(spacing: 8) {
            if let question = state.question {
                InquiryCard(inquiry: question, needsKey: state.needsKey, answer: actions.answer).id(question.id).transition(Entering(entrance: look.motion.entrance))
            }
            ChatComposer(
                composer: composer, draft: $draft, hint: hint, isUnderWay: state.standing.isUnderWay, flight: flight, level: level, hasStage: !isNew, actions: actions
            )
        }
        .padding(.horizontal, 12)
        .padding(.top, 6)
        .padding(.bottom, 6)
        .animation(look.motion.quick, value: state.question)
    }

    private var hint: String {
        if state.question != nil { return localized("Cevabını yaz") }
        if composer.listensOn { return localized("Dinliyorum, devam et") }
        if !composer.tray.items.isEmpty, !state.standing.isUnderWay { return localized("Bununla ne yapayım?") }
        if isNew { return localized("Yaz ya da dokunup konuş") }
        return state.standing.isUnderWay ? localized("Araya gir ya da ekle") : localized("Devam et")
    }

    private var helping: Int { state.helpers.count { if case .running = $0.state { true } else { false } } }
}

/// A chat in which nothing was asked yet: the stage of the look, large, as the talk button.
private struct NewChat: View {
    let flight: Flight
    let level: @MainActor () -> Double
    let others: ComposerState.Others
    let actions: ChatActions
    @Environment(\.isBare) private var isBare
    @Environment(\.isStageOnly) private var isStageOnly

    var body: some View {
        GeometryReader { area in
            VStack(spacing: 10) {
                StageButton(flight: flight, level: level, talk: actions.talk)
                    // words are never cut for it
                    .frame(minHeight: 88, maxHeight: max(min(area.size.height * 0.54, 360), 88))
                    .anchorPreference(key: NewChatAnchors.self, value: .bounds) { NewChatAnchors(stage: $0) }
                VStack(spacing: 10) {
                    Text(localized("Ne yapayım?"))
                        .typeset(\.sentence)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityAddTraits(.isHeader)
                    if others.underWay > 0 { OthersLine(others: others, open: actions.openOthers).fixedSize(horizontal: false, vertical: true) }
                }
                .opacity(isBare || isStageOnly ? 0 : 1)
                .padding(.horizontal, ChatSpace.margin)
                .anchorPreference(key: NewChatAnchors.self, value: .bounds) { NewChatAnchors(calm: [$0]) }
                // some stages mirror themselves on the ground below them
                .padding(.top, min(area.size.height * 0.08, 44))
            }
            .multilineTextAlignment(.center)
            // as on the first page: larger letters would break a word in two
            .dynamicTypeSize(...DynamicTypeSize.accessibility3)
            .frame(width: area.size.width, height: area.size.height)
        }
    }
}

/// Where the stage and the text lie on a new chat, so the aura radiates from the stage and gives way behind the words.
struct NewChatAnchors: PreferenceKey {
    var stage: Anchor<CGRect>? = nil
    var calm: [Anchor<CGRect>] = []

    static let defaultValue = NewChatAnchors()

    static func reduce(value: inout NewChatAnchors, nextValue: () -> NewChatAnchors) {
        let next = nextValue()
        value.stage = value.stage ?? next.stage
        value.calm += next.calm
    }
}

/// Quiets the aura and backdrop where words stand on a new chat.
private struct NewChatCalm: View {
    let strength: Double
    let place: CGRect
    @Environment(\.colors) private var colors
    private static let soft: CGFloat = 44

    var body: some View {
        let area = place.insetBy(dx: -Self.soft, dy: -Self.soft * 0.8)
        Rectangle()
            .fill(ShaderLibrary.bundle(.module).calm(.boundingRect, .float(Self.soft), .float(strength), .color(colors.ground)))
            .frame(width: area.width, height: area.height)
            .position(x: area.midX, y: area.midY)
    }
}

/// What else is under way, and whether any of that waits for him.
private struct OthersLine: View {
    let others: ComposerState.Others
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            HStack(spacing: 6) {
                Sign(others.asking > 0 ? .question : .clock)
                Text(others.asking > 0 ? localized("\(others.underWay) iş sürüyor, \(others.asking) tanesi seni bekliyor") : localized("\(others.underWay) iş sürüyor"))
            }
            .chat(.step)
            .foregroundStyle(others.asking > 0 ? .warning : .soft)
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
