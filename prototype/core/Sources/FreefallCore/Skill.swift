import Foundation

/// How a control is found again: by what it is and says, never by its place.
public struct Target: Codable, Equatable, Sendable {
    public let role: Role
    public let label: String
    /// Position among controls that look the same, such as the hour and minute wheels.
    public let ordinal: Int

    public init(role: Role, label: String, ordinal: Int) {
        self.role = role
        self.label = label
        self.ordinal = ordinal
    }
}

public enum SkillStep: Codable, Equatable, Sendable {
    case launch(bundleID: String)
    case tap(Target)
    /// A switch, wheel or slider is brought to a value instead of being touched blindly.
    case set(Target, value: String)
    case type(Target, text: String)
    case enter
    case scroll(Direction)
    case back
    case home
}

/// A task that worked once, kept as steps that need no model.
public struct Skill: Codable, Equatable, Sendable {
    public let task: String
    public let steps: [SkillStep]
    /// Labels of the last screen, to check that a replay ended in the same place.
    public let lastLabels: [String]
    /// A question has to be answered from the last screen every time; a command does not.
    public let isQuestion: Bool
    /// How many model runs took exactly these steps. One run can be wrong, so replay starts at two.
    public let confirmations: Int

    public var isTrusted: Bool { confirmations >= 2 }

    public init(task: String, steps: [SkillStep], lastLabels: [String], isQuestion: Bool, confirmations: Int) {
        self.task = task
        self.steps = steps
        self.lastLabels = lastLabels
        self.isQuestion = isQuestion
        self.confirmations = confirmations
    }
}

/// What to remember after a run: a new skill, or the known one with one more confirmation when the steps agree.
public func learned(_ new: Skill, known: Skill?) -> Skill {
    let count = known?.steps == new.steps ? (known?.confirmations ?? 0) + 1 : 1
    return Skill(task: new.task, steps: new.steps, lastLabels: new.lastLabels, isQuestion: new.isQuestion, confirmations: count)
}

private let relativeTimes = [
    "bugün", "yarın", "dün", "şimdi", "akşam", "sabah", "hafta", "pazartesi", "salı", "çarşamba", "perşembe", "cuma", "cumartesi", "pazar",
    "today", "tomorrow", "yesterday", "tonight", "week", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
]

/// Steps are worth keeping only if they mean the same next time: they start from an app, name no dates, and do
/// nothing that must not happen twice.
public func isRepeatable(task: String, steps: [SkillStep], didIrreversibleStep: Bool) -> Bool {
    guard case .launch? = steps.first, !didIrreversibleStep else { return false }
    let request = words(of: task)
    guard !relativeTimes.contains(where: { request.contains(" \($0)") }) else { return false }
    return steps.allSatisfy { step in
        switch step {
        case let .tap(target), let .set(target, _), let .type(target, _): !target.label.contains(where: \.isNumber)
        case .launch, .enter, .scroll, .back, .home: true
        }
    }
}

/// The key under which a task is remembered: case, punctuation and spacing do not matter.
public func skillKey(_ task: String) -> String {
    task.lowercased(with: Locale(identifier: "tr_TR"))
        .map { $0.isLetter || $0.isNumber ? String($0) : " " }.joined()
        .split(separator: " ").joined(separator: " ")
}

public func find(_ target: Target, on screen: Screen) -> Item? {
    let alike = screen.items.filter { $0.role == target.role && $0.label == target.label }
    return alike.indices.contains(target.ordinal) ? alike[target.ordinal] : nil
}

public func target(for item: Item, on screen: Screen) -> Target {
    let alike = screen.items.filter { $0.role == item.role && $0.label == item.label }
    return Target(role: item.role, label: item.label, ordinal: alike.firstIndex(of: item) ?? 0)
}

/// Did a replay end where the original run ended? Half of the labels is enough, because dates and counts change.
public func endsLike(_ skill: Skill, screen: Screen) -> Bool {
    guard !skill.lastLabels.isEmpty else { return true }
    let now = Set(screen.items.map(\.label))
    return skill.lastLabels.filter(now.contains).count * 2 >= skill.lastLabels.count
}
