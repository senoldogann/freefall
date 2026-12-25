import Reflex

/// What the Mac told last, to be looked at while it is away. It can be changed only together with the Mac.
struct LastSeen: Codable, Equatable, Sendable {
    var plans: [Plan] = []
    var memory: [Remembered] = []
    var brain: Brains.Choice?
    var brains: [Brains.Row] = []

    static let file = KeptFile<Self>("last-seen.json")
}
