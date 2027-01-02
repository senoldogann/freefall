import Foundation
import Observation

/// Words that have just come and are still fading in.
struct Arrival: Hashable, Sendable {
    /// The first letter of them, counted as iOS counts the letters of a laid out text.
    let start: Int
    let time: Double

    /// As long and along the same curve as in T3 Code: fast at first.
    static let fade = 0.2

    func opacity(at time: Double) -> Double {
        let left = 1 - min(max((time - self.time) / Self.fade, 0), 1)
        return 1 - left * left
    }
}

/// The answer that is being written, as far as it is to be seen. Only the row that shows it follows it.
@MainActor
@Observable
final class Reveal {
    struct Shown: Identifiable, Equatable {
        let block: ChatBlock
        let arrivals: [Arrival]
        var id: Int { block.id }
    }

    private(set) var shown: [Shown] = [] { didSet { if hasWords == shown.isEmpty { hasWords.toggle() } } }
    /// Whoever only asks whether there is something to be seen is not told with every word.
    private(set) var hasWords = false

    /// All that has arrived, also what is not to be seen yet.
    @ObservationIgnored private(set) var received = ""
    @ObservationIgnored private var pacer = StreamPacer()
    @ObservationIgnored private var text = ChatText()
    @ObservationIgnored private var visible = 0
    /// Whether nothing more comes, and whether the end is to be seen.
    @ObservationIgnored private var isWhole = false
    @ObservationIgnored private var isAtEnd = false
    @ObservationIgnored private var clock: Task<Void, Never>?

    /// Whether an answer goes on from what is here, so that it can take its place without a jump.
    func isBeginning(of whole: String) -> Bool { !received.isEmpty && whole.hasPrefix(received.trimmingCharacters(in: .whitespacesAndNewlines)) }

    /// `text` is the whole of it so far. With Reduce Motion it is there at once.
    func receive(_ text: String, isStill: Bool, at time: Double) {
        guard text != received else { return }
        take(text, at: time)
        move(isStill: isStill, at: time)
    }

    /// The answer is there as a whole. What has not been seen of it comes quickly.
    func finish(_ whole: String, isStill: Bool, at time: Double) {
        guard !isWhole else { return }
        take(whole, at: time)
        isWhole = true
        pacer.finish(at: time)
        move(isStill: isStill, at: time)
    }

    private func take(_ text: String, at time: Double) {
        if !text.hasPrefix(received) { (pacer, self.text, visible, isWhole, isAtEnd, shown) = (StreamPacer(), ChatText(), 0, false, false, []) }
        received = text
        pacer.receive(text, at: time)
    }

    private func move(isStill: Bool, at time: Double) {
        guard !isStill else {
            clock?.cancel()
            clock = nil
            show(received.utf8.count)
            return shown = text.blocks.map { Shown(block: $0, arrivals: []) }
        }
        // the first words are not kept waiting for the clock
        if visible == 0 { advance(to: time) }
        guard clock == nil else { return }
        guard isUnfinished(at: time) else { return }
        // words come thirty times a second, as in T3 Code. They fade in at the rate of the screen (`FadingText`).
        clock = Task { [weak self] in
            while true {
                do { try await Task.sleep(for: .milliseconds(33)) } catch { return }
                guard let self else { return }
                let now = Clock.seconds(at: .now)
                advance(to: now)
                guard isUnfinished(at: now) else { return clock = nil }
            }
        }
    }

    private func isUnfinished(at time: Double) -> Bool { pacer.isWaiting(at: time) || shown.contains { !$0.arrivals.isEmpty } }

    /// Shows what is due at this time.
    func advance(to time: Double) {
        show(pacer.revealed(at: time))
        let next = text.blocks.enumerated().map { place, block in
            let old = shown.indices.contains(place) ? shown[place] : nil
            var arrivals = old?.arrivals.filter { time - $0.time < Arrival.fade } ?? []
            guard old?.block != block else { return Shown(block: block, arrivals: arrivals) }
            let before = old?.block.letters ?? 0
            if block.letters > before { arrivals.append(Arrival(start: before, time: time)) }
            return Shown(block: block, arrivals: arrivals)
        }
        if next != shown { shown = next }
    }

    private func show(_ count: Int) {
        let isEnd = isWhole && count == received.utf8.count
        guard count != visible || isEnd != isAtEnd else { return }
        (visible, isAtEnd) = (count, isEnd)
        let seen = String(Substring(received.utf8.prefix(count)))
        if isEnd { text.showWhole(seen) } else { text.show(seen) }
    }
}

extension ChatBlock {
    /// How many letters fade in with it, as iOS counts them. What is no running text comes as a whole.
    var letters: Int {
        switch content {
        case let .heading(text), let .code(text): text.utf16.count
        case let .text(text): text.plain.utf16.count
        case let .points(points): points.reduce(0) { $0 + $1.text.plain.utf16.count }
        case let .table(table): table.rows.count
        }
    }
}
