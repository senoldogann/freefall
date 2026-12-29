import Foundation
import Synchronization
import Testing

struct KeeperTests {
    @Test("A state from before carries no port, and one from now does")
    func statePort() throws {
        let before = try JSONDecoder().decode(RouteWire.State.self, from: Data(#"{"hasWay":true,"isIntroduced":true,"address":"100.64.0.42","isShutOut":false}"#.utf8))
        #expect(before.port == nil)
        let now = try JSONDecoder().decode(RouteWire.State.self, from: Data(#"{"hasWay":true,"isIntroduced":true,"address":"100.64.0.42","port":58104,"isShutOut":false}"#.utf8))
        #expect(now.port == 58104)
    }

    @Test("An opening that succeeds after cancellation is kept and watched")
    func keepsCancelledSuccess() async throws {
        let route = RouteProbe()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.begin(through: 1)
        try await wait(for: "the first attempt") { await route.attempts == 1 }

        await keeper.moved(to: .mobile)
        await route.complete(1, with: .ready(ms: 0, port: 58104, after: []))

        try await wait(for: "a watch on the open way") { await route.isWatched }
        #expect(await route.cancelled[1] == true)
        #expect(await keeper.state.hasWay)
        #expect(await keeper.state.port == 58104)
        await route.endWatch()
    }

    @Test("A network change checks the engine before cancelling an opening")
    func checksBeforeCancelling() async throws {
        let route = RouteProbe()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.begin(through: 1)
        try await wait(for: "the first attempt") { await route.attempts == 1 }

        await route.pauseNextCheck()
        let movement = Task { await keeper.moved(to: .mobile) }
        try await wait(for: "the engine check") { await route.isChecking }
        await route.complete(1, with: .ready(ms: 0, port: 58104, after: []))
        try await wait(for: "a watch while the check is pending") { await route.isWatched }
        #expect(await route.cancelled[1] == false)

        await route.finishCheck()
        await movement.value
        #expect(await keeper.state.hasWay)
        #expect(await route.attempts == 1)
        await route.endWatch()
    }

    @Test("A check that finds no open way replaces an attempt still in flight")
    func replacesAnOpening() async throws {
        let route = RouteProbe()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.begin(through: 1)
        try await wait(for: "the first attempt") { await route.attempts == 1 }

        await keeper.check()
        try await wait(for: "a replacement before the first attempt finishes") { await route.attempts == 2 }
        await route.complete(1, with: .failed([]))
        try await wait(for: "the first attempt to return") { await route.cancelled[1] != nil }
        await route.complete(2, with: .ready(ms: 0, port: 58104, after: []))

        try await wait(for: "a watch on the replacement") { await route.isWatched }
        #expect(await route.cancelled[1] == true)
        #expect(await route.cancelled[2] == false)
        #expect(await keeper.state.hasWay)
        await keeper.moved(to: .mobile)
        await route.endWatch()
    }

    @Test("Finding the engine already open leaves the pending attempt alone")
    func findingAnOpenWayDoesNotCancel() async throws {
        let route = RouteProbe()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.begin(through: 1)
        try await wait(for: "the first attempt") { await route.attempts == 1 }

        await route.foundOpenWay()
        await keeper.check()
        await route.complete(1, with: .ready(ms: 0, port: 58104, after: []))

        try await wait(for: "the first attempt to return") { await route.cancelled[1] != nil }
        #expect(await route.cancelled[1] == false)
        #expect(await keeper.state.hasWay)
        await keeper.moved(to: .mobile)
        await route.endWatch()
    }

    @Test("An opening failure publishes a diagnostic without requesting an engine check")
    func reportsFailurePassively() async throws {
        let route = RouteProbe()
        let updates = Mutex<[Keeper.Update]>([])
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { update in updates.withLock { $0.append(update) } }, note: { _ in })
        await keeper.begin(through: 1)
        try await wait(for: "the first attempt") { await route.attempts == 1 }

        let failure = RouteWire.Failure(stage: .firstTCP, ms: 1, port: 49152, portSource: .usual, service: nil, error: "ConnectionRefused")
        await route.complete(1, with: .failed([failure]))

        try await wait(for: "the diagnostic") { await keeper.state.routeFailures == [failure] }
        let published = updates.withLock { $0 }
        #expect(published == [.state, .diagnostics])
        await keeper.moved(to: .mobile)
    }

    @Test("Whoever leaves the Wi-Fi while the image is brought keeps the way that is open")
    func keepsTheWayWithoutAnImage() async throws {
        let route = RouteProbe()
        await route.willSay([.failed("no network")])
        await route.foundOpenWay()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.moved(to: .wifi)
        try await wait(for: "the first try") { await route.images == 1 }
        await keeper.moved(to: .mobile)
        #expect(await keeper.state.hasWay)
        #expect(await route.attempts == 0)
        #expect(await route.images == 1)
        await route.endWatch()
    }

    @Test("On mobile data nobody asks for the image, and back on Wi-Fi somebody does")
    func leavesTheImageOnMobileData() async throws {
        let route = RouteProbe()
        await route.foundOpenWay()
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.moved(to: .mobile)
        #expect(await keeper.state.hasWay)
        #expect(await route.images == 0)
        await keeper.moved(to: .wifi)
        try await wait(for: "the image") { await route.images == 1 }
        await route.endWatch()
    }

    @Test("The page hears how it stands with the image, and one that is there is not fetched again")
    func tellsOfTheImage() async throws {
        let route = RouteProbe()
        await route.foundOpenWay()
        await route.willSay([.failed("noDisk(404)")])
        let keeper = Keeper(holder: route, inviting: { _ in .failed("nobody") }, tell: { _ in }, note: { _ in })
        await keeper.moved(to: .mobile)
        try await wait(for: "that it is missing") { await keeper.state.image == .needsWiFi }
        await keeper.moved(to: .wifi)
        try await wait(for: "why it did not come") { await keeper.state.image == .failed("noDisk(404)") }
        // he wants it once more and does not wait for the next try
        await keeper.image()
        try await wait(for: "the image") { await keeper.state.image == .ready }
        let brought = await route.images
        await route.finds(true)
        await keeper.moved(to: .mobile)
        await keeper.moved(to: .wifi)
        try await Task.sleep(for: .milliseconds(100))
        #expect(await route.images == brought)
        #expect(await keeper.state.image == .ready)
        await route.endWatch()
    }

    @Test("The page learns what became of the offer to pair, and an older one says nothing about it any more")
    func tellsOfTheInvitation() async throws {
        let (answers, answer) = AsyncStream<Holder.Invited>.makeStream()
        let names = Mutex<[String]>([])
        let keeper = Keeper(holder: RouteProbe(), inviting: { name in
            let isFirst = names.withLock { $0.append(name); return $0.count == 1 }
            // the engine ends the first one as soon as the second begins
            if isFirst { try? await Task.sleep(for: .milliseconds(50)); return .failed("begun anew") }
            return await answers.first { _ in true } ?? .failed("nobody")
        }, tell: { _ in }, note: { _ in })
        await keeper.moved(to: .mobile)
        await keeper.invite()
        #expect(await keeper.state.invitation == .failed(.noWiFi))
        await keeper.moved(to: .wifi)
        await keeper.invite()
        try await wait(for: "the first offer") { names.withLock { $0.count == 1 } }
        await keeper.invite()
        try await wait(for: "the second offer") { names.withLock { $0.count == 2 } }
        try await Task.sleep(for: .milliseconds(100))
        let second = names.withLock { $0[1] }
        #expect(await keeper.state.invitation == .waiting(name: second))
        answer.yield(.failed("nobody agreed in time, last: nobody knocked"))
        try await wait(for: "the end of it") { await keeper.state.invitation == .failed(.late) }
        await keeper.moved(to: .mobile)
    }

    @Test("Apple's answer gives the ticket or the number of the refusal")
    func readsTheTicket() throws {
        let list = try PropertyListSerialization.data(fromPropertyList: ["Cryptex1,Ticket": Data([1, 2, 3])], format: .xml, options: 0)
        #expect(try DeveloperImage.ticket(in: Data("STATUS=0&MESSAGE=SUCCESS&REQUEST_STRING=".utf8) + list) == Data([1, 2, 3]))
        #expect(throws: DeveloperImage.Trouble.self) { try DeveloperImage.ticket(in: Data("STATUS=94&MESSAGE=This device isn't eligible for the requested build.".utf8)) }
    }

    private func wait(for event: Comment, _ happened: () async -> Bool) async throws {
        let until = ContinuousClock.now + .seconds(2)
        while ContinuousClock.now < until {
            if await happened() { return }
            try await Task.sleep(for: .milliseconds(5))
        }
        try #require(await happened(), event)
    }
}

/// Holds each engine reply until the test decides which of the concurrent calls is answered first.
private actor RouteProbe: RouteHolding {
    private(set) var attempts = 0
    private(set) var cancelled: [Int: Bool] = [:]
    private(set) var isWatched = false
    private var pending: [Int: CheckedContinuation<Holder.Opening, Never>] = [:]
    private var check: CheckedContinuation<Void, Never>?
    private var shouldPauseNextCheck = false
    private var hasOpenWay = false
    private(set) var images = 0
    private var says: [Holder.Imaged] = []
    /// One for each way that was open.
    private var watches: [AsyncStream<String>.Continuation] = []

    func open() async -> Holder.Opening {
        attempts += 1
        let attempt = attempts
        let answer = await withCheckedContinuation { pending[attempt] = $0 }
        cancelled[attempt] = Task.isCancelled
        return answer
    }

    func complete(_ attempt: Int, with answer: Holder.Opening) {
        if case .ready = answer { hasOpenWay = true }
        pending.removeValue(forKey: attempt)?.resume(returning: answer)
    }

    func willSay(_ images: [Holder.Imaged]) { says = images }

    /// Whether the image is there before anybody has brought it.
    var isImaged: Bool? = false
    func finds(_ image: Bool?) { isImaged = image }
    func hasImage() async -> Bool? { isImaged }

    func seeToImage() async -> Holder.Imaged {
        images += 1
        return says.isEmpty ? .isThere : says.removeFirst()
    }

    var isChecking: Bool { check != nil }

    func pauseNextCheck() { shouldPauseNextCheck = true }

    func finishCheck() {
        check?.resume()
        check = nil
    }

    func isOpen() async -> Bool {
        if shouldPauseNextCheck {
            shouldPauseNextCheck = false
            await withCheckedContinuation { check = $0 }
        }
        return hasOpenWay
    }

    func foundOpenWay() { hasOpenWay = true }

    func untilGone() async -> String {
        isWatched = true
        let (watch, end) = AsyncStream<String>.makeStream()
        watches.append(end)
        for await reason in watch { return reason }
        return "test ended"
    }

    func endWatch() { watches.forEach { $0.finish() } }
    func drop() async { hasOpenWay = false }
    func work(_ op: String) async -> Holder.Work? { nil }
    func rest() async {}
}
