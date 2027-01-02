import Foundation

/// What this phone has planned by itself, as the engine tells it (`freefall_here_plans`).
struct KeptPlans: Decodable, Equatable, Sendable {
    /// One time of a plan. The number alone is given again when the plan that had it is over.
    struct Time: Codable, Equatable, Sendable {
        let plan: Int
        /// What the clock showed then: "2026-12-29T08:00:00".
        let at: String
    }

    /// A plan, and when iOS has to say something about it: never while it is paused, nor for a place.
    struct Row: Decodable, Equatable, Identifiable, Sendable {
        let plan: Plan
        let slots: [Slot]

        var id: Int { plan.id }

        init(plan: Plan, slots: [Slot]) { (self.plan, self.slots) = (plan, slots) }

        private enum CodingKeys: CodingKey { case slots }

        init(from decoder: any Decoder) throws {
            plan = try Plan(from: decoder)
            slots = try decoder.container(keyedBy: CodingKeys.self).decode([Slot].self, forKey: .slots)
        }
    }

    /// How he starts one: for its time, or now from the page.
    enum Start: Encodable, Equatable, Sendable {
        case due(Time, task: String)
        case now(Plan)

        private enum Key: CodingKey { case plan, at, id, task, since }

        func encode(to encoder: any Encoder) throws {
            var fields = encoder.container(keyedBy: Key.self)
            switch self {
            case let .due(time, task):
                try fields.encode(time.plan, forKey: .plan)
                try fields.encode(time.at, forKey: .at)
                try fields.encode(task, forKey: .task)
            case let .now(plan):
                try fields.encode(plan.id, forKey: .id)
                try fields.encode(plan.task, forKey: .task)
                try fields.encodeIfPresent(plan.since, forKey: .since)
            }
        }
    }

    /// When iOS has to say something.
    struct Slot: Decodable, Equatable, Sendable {
        enum Kind: String, Decodable { case once, daily, weekly }
        let kind: Kind
        /// "2026-12-29", only of one for a single time.
        let date: String?
        /// 1 is Monday, only of a weekly one.
        let day: Int?
        let hour: Int
        let minute: Int
    }

    struct Due: Decodable, Equatable, Sendable {
        let plan: Int
        let at: String
        /// From then on it is too late.
        let until: String

        var time: Time { Time(plan: plan, at: at) }
    }

    struct Trouble: Decodable, Equatable, Sendable {
        let plan: Int
        let at: String
        let task: String
        /// It was begun, and nobody knows what came of it.
        let isUncertain: Bool

        private enum CodingKeys: String, CodingKey {
            case plan, at, task
            case isUncertain = "is_uncertain"
        }
    }

    let plans: [Row]
    let due: [Due]
    let troubles: [Trouble]

    enum TouchStatus: Equatable {
        case unreadable, uncertain, missed, notPending, notFound
    }

    /// Without a due occurrence, report only what is in the book. A plan number alone does not identify an occurrence.
    static func touchStatus(_ plan: Int, in page: KeptPlans?) -> TouchStatus {
        guard let page else { return .unreadable }
        let matches = page.troubles.filter { $0.plan == plan }
        if matches.contains(where: { $0.isUncertain }) { return .uncertain }
        if !matches.isEmpty { return .missed }
        return page.plans.contains(where: { $0.id == plan }) ? .notPending : .notFound
    }
}
