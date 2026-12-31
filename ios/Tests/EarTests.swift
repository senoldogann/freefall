import Reflex
import Testing

@testable import Freefall

@MainActor
struct EarTests {
    /// Poll every 20 ms as Assistant.follow does, comparing with the original transcript timer.
    /// The first stretch of speech ends at zero. A missing buffer gives no evidence of silence.
    private func delivery(words: [Int], clear: Bool = false, empty: Bool = false, level: (Int) -> Float?) -> (before: Int?, after: Int?) {
        let ear = Ear()
        let start = ContinuousClock.now + .seconds(1)
        var before: Int?
        var after: Int?
        var word: ContinuousClock.Instant?
        for ms in stride(from: -800, through: 10_000, by: 20) {
            let now = start + .milliseconds(ms)
            if let sound = level(ms) { ear.count(sound, 20, .success(1), at: now) }
            if words.contains(ms) { word = now }
            guard let word else { continue }
            if before == nil, Ending(isEmpty: empty, isClear: clear, sinceWord: now - word, sinceVoice: now - ear.lastVoice,
                                     isQuiet: ear.level < Ear.voice, patience: Ending.patience).isOver {
                before = ms
            }
            if after == nil, ear.isOver(isEmpty: empty, isClear: clear, since: word, patience: Ending.patience, at: now) {
                after = ms
            }
            if before != nil && after != nil { break }
        }
        return (before, after)
    }

    @Test("The full second of silence counts, with at least 250 ms for the latest correction")
    func lateWord() {
        let late = delivery(words: [600]) { $0 <= 0 ? 1 : 0 }
        #expect(late.before == 1_620)
        #expect(late.after == 1_020)

        let corrected = delivery(words: [600, 980]) { $0 <= 0 ? 1 : 0 }
        #expect(corrected.before == 2_000)
        #expect(corrected.after == 1_240)
    }

    @Test("Speech resuming before the pause ends cancels the credit, even between polls of the words")
    func resumed() {
        let times = delivery(words: [600, 1_400]) { $0 <= 0 || (980...1_200).contains($0) ? 1 : 0 }
        #expect(times.before == 2_420)
        #expect(times.after == 2_220)
    }

    @Test("An uninterrupted sound still needs two seconds without news")
    func noisy() {
        let times = delivery(words: [600]) { _ in 1 }
        #expect(times.before == 2_620)
        #expect(times.after == times.before)
    }

    @Test("Soft speech, the opening tap alone and a missing microphone all use the original timer")
    func noVoice() {
        let soft = delivery(words: [600]) { $0 <= 0 ? Ear.voice.nextDown : 0 }
        let tap = delivery(words: [600]) { $0 < -500 ? 1 : 0 }
        let missing = delivery(words: [600]) { _ in nil }
        for times in [soft, tap, missing] {
            #expect(times.before == 1_620)
            #expect(times.after == times.before)
        }
    }

    @Test("A gap or a stopped microphone cannot stand in for quiet buffers")
    func missingAudio() {
        let gap = delivery(words: [600]) { $0 <= 0 ? 1 : ($0 <= 800 ? nil : 0) }
        let stopped = delivery(words: [980]) { $0 <= 0 ? 1 : ($0 <= 1_040 ? 0 : nil) }
        #expect(gap.before == 1_620)
        #expect(gap.after == gap.before)
        #expect(stopped.before == 2_000)
        #expect(stopped.after == stopped.before)
    }

    @Test("Clear requests keep their short correction window and silence alone keeps its patience")
    func unchanged() {
        let clear = delivery(words: [600], clear: true) { $0 <= 0 ? 1 : 0 }
        let empty = delivery(words: [0], empty: true) { $0 <= 0 ? 1 : 0 }
        #expect(clear.before == 740)
        #expect(clear.after == clear.before)
        #expect(empty.before == 8_020)
        #expect(empty.after == empty.before)
    }
}
