import Testing

@testable import Freefall

struct CallerDeadlineTests {
    @Test("An entered caller has three seconds in all, even if it sends a fragment")
    func entered() {
        let start = ContinuousClock.now
        var silent = CallerDeadline(.entered, at: start)
        #expect(silent.until == start.advanced(by: .seconds(3)))
        let acceptedAfterSilence = silent.acceptsBytes(at: start.advanced(by: .seconds(3)))
        #expect(!acceptedAfterSilence)

        var fragmented = CallerDeadline(.entered, at: start)
        let acceptedBeforeExpiry = fragmented.acceptsBytes(at: start.advanced(by: .seconds(2)))
        #expect(acceptedBeforeExpiry)
        #expect(fragmented.until == start.advanced(by: .seconds(3)))
    }

    @Test("The Mac can first answer our call after five seconds, but its fragments buy no further time")
    func called() {
        let start = ContinuousClock.now
        var call = CallerDeadline(.called, at: start)
        let first = call.acceptsBytes(at: start.advanced(by: .seconds(5)))
        #expect(first)
        #expect(call.until == start.advanced(by: .seconds(8)))
        let fragment = call.acceptsBytes(at: start.advanced(by: .seconds(7)))
        #expect(fragment)
        #expect(call.until == start.advanced(by: .seconds(8)))
        let expired = call.acceptsBytes(at: start.advanced(by: .seconds(8)))
        #expect(!expired)
    }

    @Test("Our call may wait fifteen seconds for its first byte, then only three more for proof")
    func overallLimit() {
        let start = ContinuousClock.now
        var silent = CallerDeadline(.called, at: start)
        let end = silent.until
        #expect(end == start.advanced(by: .seconds(15)))
        let acceptedAfterSilence = silent.acceptsBytes(at: end)
        #expect(!acceptedAfterSilence)

        var late = CallerDeadline(.called, at: start)
        let first = end.advanced(by: .milliseconds(-1))
        let acceptedBeforeExpiry = late.acceptsBytes(at: first)
        #expect(acceptedBeforeExpiry)
        #expect(late.until == first.advanced(by: .seconds(3)))
        let beyondProof = late.acceptsBytes(at: start.advanced(by: .seconds(18)))
        #expect(!beyondProof)
    }
}
