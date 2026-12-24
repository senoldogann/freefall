import FreefallCore
import XCTest

/// Settings of a session. The Mac puts this file into the runner's Documents folder once, at installation.
struct SessionConfig: Codable {
    let brain: URL
    let token: String
    let model: String
    let reach: String
    /// The session starts in the first one and can open no other; empty means every app.
    let onlyApps: [String]
    /// Run once when the runner starts.
    let tasksAtStart: [String]
    /// The runner ends by itself after this many seconds.
    let lifetimeSeconds: Double
}

private struct ReportLine: Encodable {
    let task: String
    let outcome: String
    let succeeded: Bool
    let usedSkill: Bool
    let modelCalls: Int
    let totalMs: Double
    let steps: [StepTiming]
}

/// Entry points. XCTest starts this bundle, from Xcode or from its icon on the Home Screen.
@MainActor
final class AgentRun: XCTestCase {
    private static let documents = URL.documentsDirectory
    private static let testApps = [
        "com.apple.Preferences", "com.apple.MobileAddressBook", "com.apple.mobilecal", "com.apple.reminders",
        "com.apple.mobilesafari", "com.apple.Maps",
    ]

    /// Started from its icon: works from its own configuration file, with no computer involved.
    func testServe() async throws {
        let file = Self.documents.appending(path: "config.json")
        try XCTSkipUnless(ProcessInfo.processInfo.environment["FREEFALL_TASKS"] == nil && FileManager.default.fileExists(atPath: file.path))
        let config = try JSONDecoder().decode(SessionConfig.self, from: Data(contentsOf: file))
        let log = Self.documents.appending(path: "session.log")
        try Data().write(to: log)
        func note(_ text: String) throws {
            let handle = try FileHandle(forWritingTo: log)
            defer { try? handle.close() }
            try handle.seekToEnd()
            try handle.write(contentsOf: Data("\(Date().ISO8601Format()) \(text)\n".utf8))
        }
        try note("started by itself")
        let (agent, phone, _) = try makeAgent(config) { _ in }
        for task in config.tasksAtStart {
            if let first = config.onlyApps.first { _ = try phone.open(bundleID: first) }
            try note(line(for: task, await agent.run(task)))
        }
        let clock = ContinuousClock()
        let start = clock.now
        while clock.now - start < .seconds(config.lifetimeSeconds) {
            try await Task.sleep(for: .seconds(10))
            try note("alive, front readable: \((try? phone.read()) != nil)")
        }
        try note("ended by itself")
    }

    /// Started from the Mac with FREEFALL_* variables, see `tools/run_tasks.py`.
    func testRunTasks() async throws {
        let environment = ProcessInfo.processInfo.environment
        guard let list = environment["FREEFALL_TASKS"] else { throw XCTSkip("no tasks given") }
        let config = SessionConfig(
            brain: try XCTUnwrap(environment["FREEFALL_BRAIN"].flatMap(URL.init(string:)), "FREEFALL_BRAIN is not a URL"),
            token: try XCTUnwrap(environment["FREEFALL_TOKEN"], "FREEFALL_TOKEN is not set"),
            model: try XCTUnwrap(environment["FREEFALL_MODEL"], "FREEFALL_MODEL is not set"),
            reach: try XCTUnwrap(environment["FREEFALL_REACH"], "FREEFALL_REACH is not set"),
            onlyApps: (environment["FREEFALL_ONLY_APPS"] ?? "").split(separator: ",").map(String.init),
            tasksAtStart: try JSONDecoder().decode([String].self, from: Data(list.utf8)),
            lifetimeSeconds: 0
        )
        let isTracing = environment["FREEFALL_TRACE"] == "1"
        let (agent, phone, skills) = try makeAgent(config) { if isTracing { print("FREEFALL_TRACE \($0)") } }
        if environment["FREEFALL_FORGET"] == "1" { try skills.forgetAll() }
        for task in config.tasksAtStart {
            if environment["FREEFALL_FROM_HOME"] == "1" { phone.startOver(bundleIDs: Self.testApps) }
            if let first = config.onlyApps.first { _ = try phone.open(bundleID: first) }
            print("FREEFALL " + line(for: task, await agent.run(task)))
        }
    }

    private func makeAgent(_ config: SessionConfig, trace: @escaping (String) -> Void) throws -> (Agent, Phone, SkillStore) {
        let reach = try XCTUnwrap(Reach(rawValue: config.reach), "unknown reach \(config.reach)")
        let all = try AppCatalog.bundled()
        let apps = config.onlyApps.isEmpty ? all : all.limited(to: config.onlyApps)
        let (phone, skills) = (Phone(apps: apps), try SkillStore())
        let address = Brain.Address(url: config.brain, token: config.token, model: config.model)
        return (Agent(phone: phone, apps: apps, skills: skills, brainAddress: address, reach: reach, trace: trace), phone, skills)
    }

    private func line(for task: String, _ report: TaskReport) -> String {
        let (text, succeeded) = switch report.outcome {
        case let .done(text): (text, true)
        case let .failed(reason): (reason, false)
        }
        let line = ReportLine(
            task: task, outcome: text, succeeded: succeeded, usedSkill: report.usedSkill, modelCalls: report.modelCalls,
            totalMs: report.totalMs, steps: report.steps
        )
        guard let json = try? JSONEncoder().encode(line) else { return "\(task): \(text)" }
        return String(decoding: json, as: UTF8.self)
    }
}
