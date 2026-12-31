import Looks
import Reflex
import Testing

@testable import Freefall

/// Whoever holds a locked phone can speak to Siri, too.
struct SiriDoorTests {
    private func refusal(_ phase: Phase, isLocked: Bool, mayOpen: Bool, order: Order?) -> SiriReply? {
        SiriDoor(phase: phase, isLocked: isLocked, trust: Trust(mode: .full, until: nil, opensWhenAsked: mayOpen), order: order).refusal
    }

    @Test("on a locked phone only what shows nothing and takes nothing away is started", arguments: [nil, Order.undo, .alarms, .near("eczane"), .person("Deneme")])
    func locked(order: Order?) {
        #expect(refusal(.idle, isLocked: true, mayOpen: false, order: order) == .locked)
        // he has said that a request to the locked phone may open it
        #expect(refusal(.idle, isLocked: true, mayOpen: true, order: order) == nil)
        #expect(refusal(.idle, isLocked: false, mayOpen: false, order: order) == nil)
    }

    @Test("what does no harm is started on a locked phone")
    func harmless() {
        #expect(refusal(.idle, isLocked: true, mayOpen: false, order: .fact(.time)) == nil)
    }

    @Test("nothing is started while a request is running", arguments: Phase.allCases)
    func busy(phase: Phase) {
        let isRunning = [.listening, .working, .asking].contains(phase)
        #expect(refusal(phase, isLocked: false, mayOpen: false, order: nil) == (isRunning ? .busy : nil))
        // somebody else does not learn whether he is being listened to
        #expect(refusal(phase, isLocked: true, mayOpen: false, order: nil) == .locked)
    }
}

@MainActor
@Suite("What Siri hears of a request")
struct SiriWaitTests {
    private let siri = SiriWait()

    @Test("no answer is prepared for Siri when it is not waiting")
    func notWaiting() {
        var prepared = false
        func reply() -> SiriReply {
            prepared = true
            return .answered("Deneme")
        }
        let heard = siri.tell(reply())
        #expect(!heard && !prepared)
    }

    @Test("what comes of it in time Siri says, and once")
    func answered() async {
        let reply = await siri.reply(for: .seconds(5)) {
            // what happens while the request is begun is not its end
            let isHeard = siri.tell(.stopped)
            #expect(!isHeard)
            Task { siri.tell(.answered("Deneme")) }
        }
        #expect(reply == .answered("Deneme"))
        let isHeardAgain = siri.tell(.answered("Deneme"))
        #expect(!isHeardAgain)
    }

    @Test("what takes longer is on its way, and Freefall says what comes of it")
    func underway() async {
        let reply = await siri.reply(for: .milliseconds(50)) {}
        #expect(reply == .underway)
        let isHeard = siri.tell(.answered("Deneme"))
        #expect(!isHeard)
    }
}
