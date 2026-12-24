import FreefallCore
import Foundation

enum Outcome: Equatable {
    case done(String)
    case failed(String)
}

struct StepTiming: Encodable {
    let action: String
    /// Waiting for the model; 0 for a step from memory.
    let thinkMs: Double
    let actMs: Double
    let settleMs: Double
}

struct TaskReport {
    let outcome: Outcome
    let usedSkill: Bool
    let modelCalls: Int
    let steps: [StepTiming]
    let totalMs: Double
}

/// What a task has done so far.
private struct Progress {
    let task: String
    var timings: [StepTiming] = []
    var irreversible: Set<Risk> = []
    var modelCalls = 0
    var usedSkill = false
}

private enum Replay {
    case arrived(Screen)
    case stopped(at: String, Screen)
}

/// The step was not taken; the reason goes to the model.
private struct Refusal: Error {
    let reason: String
}

/// Runs one task: from memory when it is trusted, otherwise with the model, one screen at a time.
@MainActor
final class Agent {
    private static let mostModelCalls = 25
    private static let mostPagesBack = 4

    private let phone: Phone
    private let apps: AppCatalog
    private let skills: SkillStore
    private let brainAddress: Brain.Address
    private let reach: Reach
    private let trace: (String) -> Void
    private let clock = ContinuousClock()

    init(
        phone: Phone, apps: AppCatalog, skills: SkillStore, brainAddress: Brain.Address, reach: Reach,
        trace: @escaping (String) -> Void
    ) {
        self.phone = phone
        self.apps = apps
        self.skills = skills
        self.brainAddress = brainAddress
        self.reach = reach
        self.trace = trace
    }

    /// Never throws: a lost connection or a stuck app ends the task, not the agent.
    func run(_ task: String) async -> TaskReport {
        let start = clock.now
        var progress = Progress(task: task)
        let outcome: Outcome
        do { outcome = try await finish(&progress) } catch { outcome = .failed("\(error)") }
        return TaskReport(
            outcome: outcome, usedSkill: progress.usedSkill, modelCalls: progress.modelCalls, steps: progress.timings,
            totalMs: ms(since: start)
        )
    }

    private func finish(_ progress: inout Progress) async throws -> Outcome {
        guard let skill = try skills.skill(for: progress.task), skill.isTrusted else {
            return try await solve(&progress, from: phone.read(), note: "")
        }
        progress.usedSkill = true
        switch try replay(skill, &progress) {
        case let .arrived(screen):
            guard skill.isQuestion else { return .done("tamam") }
            return try await solve(&progress, from: screen, note: "The phone already went to the right page.")
        case let .stopped(step, screen):
            // The app changed since the task was learned: forget it and let the model go on from here.
            try skills.forget(progress.task)
            return try await solve(&progress, from: screen, note: "A remembered way of doing this stopped at: \(step).")
        }
    }

    // MARK: With the model

    private func solve(_ progress: inout Progress, from first: Screen, note: String) async throws -> Outcome {
        let brain = try await Brain(address: brainAddress)
        defer { brain.hangUp() }
        var screen = first
        var path: [SkillStep] = []
        var outcome: Outcome?
        var message = ["Task: \(progress.task)", "Installed apps: \(apps.shortList)", note, shown(screen)]
            .filter { !$0.isEmpty }.joined(separator: "\n")

        for _ in 0..<Self.mostModelCalls {
            progress.modelCalls += 1
            let seen = screen
            var results: [String] = []
            var waitingSince = clock.now
            var isPageGone = false
            trace(message)
            try await brain.ask(message) { [self] line in
                guard outcome == nil, !isPageGone else { return }
                let thinkMs = ms(since: waitingSince)
                let acting = clock.now
                defer { waitingSince = clock.now }
                let action: Action
                do { action = try parseAction(line) } catch {
                    results.append("\(line): not an action line")
                    return
                }
                if let end = ending(action) {
                    outcome = end
                    progress.timings.append(StepTiming(action: line, thinkMs: thinkMs, actMs: 0, settleMs: 0))
                    if case .done = end { try remember(progress, path, screen, isQuestion: isAnswer(action)) }
                    return
                }
                do {
                    let step = try take(action, seen: seen, &progress)
                    let actMs = ms(since: acting)
                    let settled = try phone.settle(after: screen)
                    progress.timings.append(StepTiming(action: line, thinkMs: thinkMs, actMs: actMs, settleMs: settled.ms))
                    results.append("\(line): " + (settled.didChange ? "ok" : "ok, but the screen did not change"))
                    screen = settled.screen
                    path.append(withFinalState(step, on: screen))
                    isPageGone = opensAnotherPage(action)
                } catch let refusal as Refusal {
                    progress.timings.append(StepTiming(action: "\(line) (\(refusal.reason))", thinkMs: thinkMs, actMs: ms(since: acting), settleMs: 0))
                    results.append("\(line): \(refusal.reason)")
                    isPageGone = true
                }
                trace(results.last ?? "")
            }
            if let outcome { return outcome }
            screen = try phone.read()
            message = (results.isEmpty ? ["Reply with an action line."] : results).joined(separator: "\n") + "\n" + shown(screen)
        }
        return .failed("stopped after \(Self.mostModelCalls) model calls")
    }

    private func ending(_ action: Action) -> Outcome? {
        switch action {
        case let .done(text), let .answer(text): .done(text)
        case let .fail(reason): .failed(reason)
        default: nil
        }
    }

    private func isAnswer(_ action: Action) -> Bool {
        if case .answer = action { return true }
        return false
    }

    /// Lines after such a step were written for a page that is gone.
    private func opensAnotherPage(_ action: Action) -> Bool {
        switch action {
        case .launch, .back, .home, .scroll, .enter: true
        case .tap, .type, .set, .wait, .done, .answer, .fail: false
        }
    }

    // MARK: One step, for the model and for replays alike

    /// Finds the item again, because pages move while the model thinks, and then acts on it.
    private func take(_ action: Action, seen: Screen, _ progress: inout Progress) throws -> SkillStep {
        switch action {
        case let .tap(index), let .type(index, _), let .set(index, _):
            guard let wanted = seen.items.first(where: { $0.index == index }) else { throw Refusal(reason: "there is no item \(index)") }
            let now = try phone.read()
            guard let item = relocate(wanted, on: now) else { throw Refusal(reason: "item \(index) is gone") }
            try touch(item, with: action, on: now, &progress)
            let target = target(for: item, on: now)
            switch action {
            case let .type(_, text): return .type(target, text: text)
            case let .set(_, value): return .set(target, value: value)
            default: return .tap(target)
            }
        case .enter:
            try pressReturn(on: phone.read(), &progress)
            return .enter
        case let .scroll(direction):
            try phone.scroll(direction)
            return .scroll(direction)
        case .back:
            try phone.goBack()
            return .back
        case .home:
            phone.goHome()
            return .home
        case let .launch(name):
            guard let bundleID = apps.bundleID(named: name) else { throw Refusal(reason: "there is no app called \(name)") }
            _ = try reporting { try phone.open(bundleID: bundleID) }
            return .launch(bundleID: bundleID)
        case .wait:
            phone.pause(seconds: 0.7)
            throw Refusal(reason: "waited")
        case .done, .answer, .fail:
            throw Refusal(reason: "nothing to do")
        }
    }

    /// The only place where a control is touched, so nothing gets past the checks.
    private func touch(_ item: Item, with action: Action, on screen: Screen, _ progress: inout Progress) throws {
        guard fits(action, item.role) else { throw Refusal(reason: "a \(item.role.rawValue) cannot take that; tap it instead") }
        guard reach.allows(action, on: item.role) else { throw Refusal(reason: "refused by the phone: this session may only look") }
        let risk = risk(ofControlNamed: item.label, on: screen)
        try check(risk, progress)
        try reporting {
            switch action {
            case let .type(_, text): try phone.type(text, into: item)
            case let .set(_, value) where item.role != .toggle: try phone.set(item, to: value)
            case let .set(_, value) where item.value == value: break
            default: try phone.tap(item)
            }
        }
        if let risk { progress.irreversible.insert(risk) }
    }

    /// Return sends, orders or searches, depending on what the key says.
    private func pressReturn(on screen: Screen, _ progress: inout Progress) throws {
        guard let key = screen.returnKey else { throw Refusal(reason: "no keyboard is up") }
        guard reach.allows(.enter, on: .field) else { throw Refusal(reason: "refused by the phone: this session may only look") }
        let risk = risk(ofControlNamed: key, on: screen)
        try check(risk, progress)
        try reporting { try phone.pressReturn() }
        if let risk { progress.irreversible.insert(risk) }
    }

    private func check(_ risk: Risk?, _ progress: Progress) throws {
        guard case let .blocked(kind) = judge(risk, task: progress.task, alreadyDone: progress.irreversible) else { return }
        let why = progress.irreversible.contains(kind) ? "it was already done once in this task" : "the task does not ask for it"
        throw Refusal(reason: "refused by the phone (\(kind.rawValue)): \(why). Do not try again")
    }

    /// What goes wrong on the phone is news for the model, not the end of the task.
    private func reporting<Value>(_ work: () throws -> Value) throws -> Value {
        do { return try work() } catch { throw Refusal(reason: "failed: \(error)") }
    }

    // MARK: From memory

    private func replay(_ skill: Skill, _ progress: inout Progress) throws -> Replay {
        var screen = try phone.read()
        for step in skill.steps {
            let acting = clock.now
            do {
                switch step {
                case let .launch(bundleID): screen = try reporting { try phone.open(bundleID: bundleID) }
                case let .tap(target): try touch(locate(target, &screen), with: .tap(0), on: screen, &progress)
                case let .set(target, value): try touch(locate(target, &screen), with: .set(0, value), on: screen, &progress)
                case let .type(target, text): try touch(locate(target, &screen), with: .type(0, text), on: screen, &progress)
                case .enter: try pressReturn(on: screen, &progress)
                case let .scroll(direction): try phone.scroll(direction)
                case .back: try phone.goBack()
                case .home: phone.goHome()
                }
            } catch let refusal as Refusal {
                return .stopped(at: "\(step) (\(refusal.reason))", screen)
            }
            let actMs = ms(since: acting)
            var settleMs = 0.0
            if case .launch = step {} else {
                let settled = try phone.settle(after: screen)
                screen = settled.screen
                settleMs = settled.ms
            }
            progress.timings.append(StepTiming(action: "\(step)", thinkMs: 0, actMs: actMs, settleMs: settleMs))
        }
        return endsLike(skill, screen: screen) ? .arrived(screen) : .stopped(at: "the last page looks different", screen)
    }

    /// A page may still be filling in, and an app opens where the owner left it, so a missing control gets a
    /// moment and then a few pages back before the replay gives up.
    private func locate(_ target: Target, _ screen: inout Screen) throws -> Item {
        if let item = find(target, on: screen) { return item }
        phone.pause(seconds: 0.3)
        screen = try phone.read()
        for _ in 0..<Self.mostPagesBack {
            if let item = find(target, on: screen) { return item }
            try phone.goBack()
            let settled = try phone.settle(after: screen)
            screen = settled.screen
            guard settled.didChange else { break }
        }
        guard let item = find(target, on: screen) else { throw Refusal(reason: "it is not there") }
        return item
    }

    private func remember(_ progress: Progress, _ path: [SkillStep], _ screen: Screen, isQuestion: Bool) throws {
        guard !progress.usedSkill,
              isRepeatable(task: progress.task, steps: path, didIrreversibleStep: !progress.irreversible.isEmpty) else { return }
        let run = Skill(task: progress.task, steps: path, lastLabels: screen.items.map(\.label), isQuestion: isQuestion, confirmations: 1)
        try skills.save(learned(run, known: skills.skill(for: progress.task)))
    }

    /// A tap on a switch is remembered as the state it led to.
    private func withFinalState(_ step: SkillStep, on screen: Screen) -> SkillStep {
        guard case let .tap(target) = step, target.role == .toggle, let item = find(target, on: screen) else { return step }
        return .set(target, value: item.value)
    }

    private func shown(_ screen: Screen) -> String { "<screen>\n\(render(screen))\n</screen>" }

    private func ms(since start: ContinuousClock.Instant) -> Double { milliseconds(clock.now - start) }
}
