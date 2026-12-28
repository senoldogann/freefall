import Reflex

/// What the Mac told last, to be looked at while it is away. It can be changed only together with the Mac.
struct LastSeen: Codable, Equatable, Sendable {
    var plans: [Plan] = []
    private(set) var hasReceivedPlans = false
    var savedPlans: [Plan]? { hasReceivedPlans ? plans : nil }

    mutating func record(plans: [Plan]) {
        self.plans = plans
        hasReceivedPlans = true
    }

    var memory: [Remembered] = []
    var brain: Brains.Choice?
    var brains: [Brains.Row] = []

    static let file = KeptFile<Self>("last-seen.json")
}
