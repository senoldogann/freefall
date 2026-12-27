import Reflex

/// What the Mac told last, to be looked at while it is away. It can be changed only together with the Mac.
struct LastSeen: Codable, Equatable, Sendable {
    var plans: [Plan] = []
    /// Files from before do not say it, and an empty list in them may be one that never came.
    private(set) var hasReceivedPlans: Bool?
    var savedPlans: [Plan]? { hasReceivedPlans == true || !plans.isEmpty ? plans : nil }

    mutating func record(plans: [Plan]) {
        self.plans = plans
        hasReceivedPlans = true
    }

    var memory: [Remembered] = []
    var brain: Brains.Choice?
    var brains: [Brains.Row] = []

    static let file = KeptFile<Self>("last-seen.json")
}
