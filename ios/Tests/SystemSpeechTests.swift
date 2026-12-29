import AVFoundation
import Synchronization
import Testing

@testable import Freefall

@MainActor
struct SystemSpeechTests {
    @Test("Stopping a system utterance settles it even without an Apple callback")
    func stopsWithoutCallback() {
        let waiting = SystemSpeechWait()
        let utterance = AVSpeechUtterance(string: "Bir")
        let calls = Mutex(0)
        waiting.begin(ObjectIdentifier(utterance)) { calls.withLock { $0 += 1 } }

        let stopped = waiting.end(nil)
        let stoppedAgain = waiting.end(nil)
        let cancelled = waiting.end(ObjectIdentifier(utterance))
        #expect(stopped)
        #expect(!stoppedAgain && !cancelled)
        #expect(calls.withLock { $0 } == 1)
    }

    @Test("Only the current system utterance can finish its wait")
    func oldCallback() {
        let waiting = SystemSpeechWait()
        let first = AVSpeechUtterance(string: "Bir")
        let second = AVSpeechUtterance(string: "İki")
        let calls = Mutex<[String]>([])

        waiting.begin(ObjectIdentifier(first)) { calls.withLock { $0.append("first") } }
        let stopped = waiting.end(nil)
        #expect(stopped)
        waiting.begin(ObjectIdentifier(second)) { calls.withLock { $0.append("second") } }

        let late = waiting.end(ObjectIdentifier(first))
        #expect(!late)
        #expect(calls.withLock { $0 } == ["first"])

        let finished = waiting.end(ObjectIdentifier(second))
        let duplicate = waiting.end(ObjectIdentifier(second))
        let stoppedAgain = waiting.end(nil)
        #expect(finished)
        #expect(!duplicate && !stoppedAgain)
        #expect(calls.withLock { $0 } == ["first", "second"])
    }
}
