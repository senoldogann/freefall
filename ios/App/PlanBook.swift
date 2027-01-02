/// What is planned, as the Mac told it last. Only the Mac changes a plan or takes it away, and what shows that it did is its next list.
struct PlanBook {
    enum Change: Equatable {
        /// Asked for, and the Mac has not told a list since in which that plan is another one or gone.
        case waiting(PlanChange)
        /// The Mac did not answer in time, or the line broke. It may have happened or not.
        case uncertain(PlanChange)
    }

    private(set) var rows: [Plan]
    /// Whether the Mac has ever told a list. An empty one is one, too.
    private(set) var hasSeenList: Bool
    /// Whether the list came over the line that is open now.
    private(set) var isCurrent = false
    private(set) var change: Change?

    init(saved: [Plan]?) {
        rows = saved ?? []
        hasSeenList = saved != nil
    }

    /// A Mac has come or gone. Whatever it knows by now it has yet to tell.
    mutating func lineChanged() {
        isCurrent = false
        timedOut()
    }

    mutating func receive(_ list: [Plan]) {
        (rows, hasSeenList, isCurrent) = (list, true, true)
        // a list with the plan still in it as it was may have been sent before the Mac heard of it
        if case let .waiting(asked) = change, list.contains(asked.plan) { return }
        change = nil
    }

    var canChange: Bool {
        if case .waiting = change { return false }
        return isCurrent
    }

    /// Whether the Mac is to be asked. Not for a plan that has changed or gone while the owner was asked whether he is sure, nor for what a Mac from before does not know.
    mutating func ask(_ wanted: PlanChange) -> Bool {
        guard canChange, wanted.isKnown, rows.contains(wanted.plan) else { return false }
        change = .waiting(wanted)
        return true
    }

    mutating func timedOut() {
        if case let .waiting(asked) = change { change = .uncertain(asked) }
    }
}
