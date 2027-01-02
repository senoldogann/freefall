import Observation
import SwiftUI

/// Everything of a chat below each other. It is worked out again when an entry comes, not with every word and not with every key he presses.
struct ChatTimeline: View, Equatable {
    let chat: ChatState.ID
    let entries: [ChatEntry]
    let helpers: [ChatHelper]
    let isUnderWay: Bool
    /// Whether the agent is at work and no row says at what.
    let isThinking: Bool
    let live: LiveText
    let last: LastAnswer
    let actions: ChatActions
    let open: (ChatPicture) -> Void

    @State private var newest = Newest()
    @State private var told = ToldTexts()
    @State private var unfolded: Set<ChatEntry.ID>
    @State private var position = ScrollPosition()
    @State private var follows = true
    /// His finger is on it. What still runs out after that is no wish of his.
    @State private var isInHand = false
    @State private var left = Left.little
    @Environment(\.look) private var look
    @Environment(\.isCalm) private var isCalm
    @Environment(\.chatScale) private var scale

    init(
        state: ChatState, live: LiveText, last: LastAnswer, unfolded: Set<ChatEntry.ID>, actions: ChatActions, open: @escaping (ChatPicture) -> Void
    ) {
        (chat, entries, helpers) = (state.id, state.entries, state.helpers)
        isUnderWay = state.standing.isUnderWay
        isThinking = state.isThinking
        (self.live, self.last, self.actions, self.open) = (live, last, actions, open)
        _unfolded = State(initialValue: unfolded)
    }

    nonisolated static func == (one: ChatTimeline, other: ChatTimeline) -> Bool {
        one.chat == other.chat && one.live === other.live && one.last == other.last && one.isUnderWay == other.isUnderWay && one.isThinking == other.isThinking && one.helpers == other.helpers && one.entries == other.entries
    }

    private struct Place: Equatable {
        let isAtEnd: Bool
        let left: Left
        let offset: CGFloat
    }

    var body: some View {
        let lines = lines, newest = newest.place(in: lines, of: entries, scale: scale)
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(lines[..<newest]) { line in VStack(alignment: .leading, spacing: 0) { row(line) } }
                // All of this is one row with nothing below it. How high a row is that was not drawn yet SwiftUI guesses by the others, and with long answers among short ones
                // the page opened behind the end of the chat, where nothing is (iOS 27.2, 2027-01-02, `ChatEndTests`)
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(lines[newest...]) { row($0) }
                    // not before the answer is whole
                    if !isUnderWay, case let .told(text)? = entries.last?.kind { ChatAnswerKeys(text: text, last: last, actions: actions) }
                    ThinkingRow(live: live, told: told, isThinking: isThinking)
                }
            }
            .padding(.top, 8)
            .padding(.bottom, 16)
        }
        .scrollPosition($position)
        .defaultScrollAnchor(.top, for: .alignment)
        .defaultScrollAnchor(.bottom, for: .initialOffset)
        .onScrollGeometryChange(for: Place.self) { scroll in
            // not by `containerSize`: between our two bars that is smaller than the page by both of them, whatever its documentation says (iOS 27.2, 2027-01-02)
            let left = scroll.contentSize.height + scroll.contentInsets.bottom - scroll.visibleRect.maxY
            return Place(isAtEnd: left < 1, left: Left(left, page: scroll.visibleRect.height), offset: scroll.contentOffset.y)
        } action: { before, place in
            let next = Following.next(follows, isAtEnd: place.isAtEnd, isDrawnBack: isInHand && place.offset < before.offset)
            if next != follows { follows = next }
            // whoever reads further up is not moved
            if next, !place.isAtEnd, !isInHand { position.scrollTo(edge: .bottom) }
            if place.left != left { left = place.left }
        }
        .onScrollPhaseChange { _, phase in isInHand = phase == .tracking || phase == .interacting }
        // he sees what he says, also if he has read further up
        .onChange(of: entries.last?.id) { if !follows, case .said? = entries.last?.kind { goToEnd() } }
        #if os(iOS)
        .scrollDismissesKeyboard(.interactively)
        #endif
        .overlay(alignment: .bottom) { toTheEnd }
        .task(id: entries.count) { await told.read(entries) }
        // no view reads the words as they arrive: a row that did cost 10 ms for each piece
        .task(id: isCalm) {
            for await text in Observations({ live.text }) { take(text) }
        }
        // what is there already when the page opens is in its first picture
        .onAppear { take(live.text) }
    }

    /// Whether something is being written is asked here, and never what.
    private var lines: [ChatLine] {
        ChatLine.lines(of: entries, helpers: helpers, isUnderWay: isUnderWay) + (live.isWriting ? [.answer(live.entry, nil)] : [])
    }

    @ViewBuilder
    private func row(_ line: ChatLine) -> some View {
        switch line {
        case let .answer(id, text): AnswerRow(id: id, text: text, isNewest: id == entries.last?.id, told: told).equatable()
        case let .steps(id, run): StepsRow(run: run, isOpen: unfolded.contains(id), toggle: { toggle(id) }, load: actions.picture, open: open)
        case let .helpers(helpers): HelpersCard(helpers: helpers)
        case let .entry(entry):
            switch entry.kind {
            case let .said(text, pictures): SaidRow(text: text, pictures: pictures, load: actions.picture, open: open)
            case let .failed(text): FailedRow(text: text)
            case let .asked(inquiry, reply): AskedRow(inquiry: inquiry, reply: reply, isOpen: unfolded.contains(entry.id)) { toggle(entry.id) }
            case let .note(from, to, text): NoteRow(from: from, to: to, text: text)
            // they are lines of their own
            case .told, .steps: EmptyView()
            }
        }
    }

    private func take(_ text: String) {
        if !text.isEmpty { told.writing.receive(text, isStill: isCalm, at: Clock.seconds(at: .now)) }
    }

    /// He wants to read what he opens, so the page stays where it is.
    private func toggle(_ id: ChatEntry.ID) {
        follows = false
        withAnimation(look.motion.quick) { unfolded.formSymmetricDifference([id]) }
    }

    /// Within a page it glides there. From further up SwiftUI would glide to an end that it only guesses, up to 1,200 points beside the real one (iOS 27.2, 2027-01-02).
    private func goToEnd() {
        follows = true
        withAnimation(left == .many ? nil : look.motion.flow) { position.scrollTo(edge: .bottom) }
    }

    private var toTheEnd: some View {
        ZStack {
            if left != .little {
                Button(action: goToEnd) {
                    Sign(.unfold).font(.system(size: 15, weight: .semibold)).frame(width: 40, height: 40).contentShape(.circle).surface(.control, in: .circle)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(localized("Sona git"))
                .padding(.bottom, 10)
                .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: left == .little ? 0.12 : 0.18), value: left == .little)
    }
}

extension ChatState {
    /// Whether the agent is at work, and nothing in the chat says at what.
    fileprivate var isThinking: Bool {
        switch standing {
        case .usingPhone, .working: break
        case .new, .waitingForPhone, .asking, .done, .failed: return false
        }
        if case let .steps(steps)? = entries.last?.kind, steps.last?.state == .running { return false }
        return !helpers.contains { if case .running = $0.state { true } else { false } }
    }
}

/// Where the newest entries begin, which are drawn as soon as the page opens. What comes later stands below them.
@MainActor
private final class Newest {
    private var first: ChatEntry.ID?

    func place(in lines: [ChatLine], of entries: [ChatEntry], scale: CGFloat) -> Int {
        let place = { [self] in lines.firstIndex { $0.id == first.map(ChatLine.ID.entry) } }
        if let known = place() { return known }
        first = ChatLine.newest(of: entries, scale: scale)
        return place() ?? 0
    }
}

/// The answers of a chat, each read once.
@MainActor
final class ToldTexts {
    /// The answer that is being written now, or was the last one.
    private(set) var writing = Reveal()
    private var taken: [ChatEntry.ID: Reveal] = [:]
    private var kept: [ChatEntry.ID: (text: String, blocks: [ChatBlock])] = [:]

    /// What is seen of an answer while it is written, and of one that was: its entry takes that over, and not a word of it moves.
    func reveal(for entry: ChatEntry.ID, text: String?, isNewest: Bool) -> Reveal? {
        guard let text else { return writing }
        if let reveal = taken[entry] { return reveal }
        guard isNewest, writing.isBeginning(of: text) else { return nil }
        taken[entry] = writing
        defer { writing = Reveal() }
        return writing
    }

    func blocks(for entry: ChatEntry.ID, text: String) -> [ChatBlock] {
        if let known = kept[entry], known.text == text { return known.blocks }
        let blocks = ChatText(text).blocks
        kept[entry] = (text, blocks)
        return blocks
    }

    /// Reads what has not been read yet beside the main thread, the newest first, before he scrolls up to it.
    func read(_ entries: [ChatEntry]) async {
        for entry in entries.reversed() {
            guard case let .told(text) = entry.kind, taken[entry.id] == nil, kept[entry.id]?.text != text else { continue }
            let blocks = await Self.read(text)
            guard !Task.isCancelled else { return }
            kept[entry.id] = (text, blocks)
        }
    }

    @concurrent
    private nonisolated static func read(_ text: String) async -> [ChatBlock] { ChatText(text).blocks }
}

/// What the agent tells, while it is written and afterwards. It stays the same view then: to lay out a long answer anew cost two to three frames (2027-01-02, 1,700 letters).
private struct AnswerRow: View, Equatable {
    let id: ChatEntry.ID
    let text: String?
    let isNewest: Bool
    let told: ToldTexts

    nonisolated static func == (one: AnswerRow, other: AnswerRow) -> Bool { one.id == other.id && one.text == other.text }

    var body: some View {
        if let reveal = told.reveal(for: id, text: text, isNewest: isNewest) {
            WrittenAnswer(reveal: reveal, text: text)
        } else if let text {
            ChatBlocks(shown: told.blocks(for: id, text: text).map { Reveal.Shown(block: $0, arrivals: []) }).modifier(AnswerPlace())
        }
    }
}

private struct AnswerPlace: ViewModifier {
    func body(content: Content) -> some View { content.padding(.horizontal, ChatSpace.margin).padding(.top, 8).padding(.bottom, 4) }
}

/// An answer that is seen while it is written. Once it is whole, its last words still come.
private struct WrittenAnswer: View {
    let reveal: Reveal
    let text: String?
    @Environment(\.isCalm) private var isCalm

    var body: some View {
        // before its first word is whole it takes no room, and the agent still thinks there (`ThinkingRow`)
        if reveal.hasWords {
            // VoiceOver reads it once it is whole
            ChatBlocks(shown: reveal.shown).modifier(AnswerPlace()).accessibilityHidden(text == nil)
        }
        Color.clear.frame(height: 0).onChange(of: text, initial: true) { if let text { reveal.finish(text, isStill: isCalm, at: Clock.seconds(at: .now)) } }
    }
}

/// The end of the chat: that the agent thinks, as long as not a word of an answer is there.
private struct ThinkingRow: View {
    let live: LiveText
    let told: ToldTexts
    let isThinking: Bool

    var body: some View {
        if isThinking, !live.isWriting || !told.writing.hasWords { LiveLine(glyph: .brain, text: localized("Düşünüyor")) }
    }
}

extension EnvironmentValues {
    /// Whether nothing may move by itself: he wishes so, or another app is in front of ours, where iOS would draw as fast as it can (`Running`).
    var isCalm: Bool { accessibilityReduceMotion || scenePhase == .background }
}
