/// What is planned, as the Mac told it last. Only the Mac takes a plan away, and what shows that it did is its next list.
struct PlanBook {
    enum Removal: Equatable {
        /// Asked for, and the Mac has not told its list since.
        case waiting(Plan)
        /// The Mac did not answer in time, or the line broke. It may be gone or not.
        case uncertain(Plan)
    }

    private(set) var rows: [Plan]
    /// Whether the Mac has ever told a list. An empty one is one, too.
    private(set) var hasSeenList: Bool
    /// Whether the list came over the line that is open now.
    private(set) var isCurrent = false
    private(set) var removal: Removal?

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
        // a list with the plan still in it may have been sent before the Mac heard of the removal
        if case let .waiting(plan) = removal, list.contains(plan) { return }
        removal = nil
    }

    var canRemove: Bool {
        if case .waiting = removal { return false }
        return isCurrent
    }

    /// Whether the Mac is to be asked. Not for a plan that has changed or gone while the owner was asked whether he is sure.
    mutating func remove(_ plan: Plan) -> Bool {
        guard canRemove, rows.contains(plan) else { return false }
        removal = .waiting(plan)
        return true
    }

    mutating func timedOut() {
        if case let .waiting(plan) = removal { removal = .uncertain(plan) }
    }
}
