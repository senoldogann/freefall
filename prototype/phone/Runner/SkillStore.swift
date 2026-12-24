import FreefallCore
import Foundation

/// Learned tasks as one JSON file each, inside the runner's own container.
struct SkillStore {
    private let folder: URL

    init() throws {
        folder = URL.documentsDirectory.appending(path: "skills", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    func skill(for task: String) throws -> Skill? {
        let file = url(for: task)
        guard FileManager.default.fileExists(atPath: file.path) else { return nil }
        return try JSONDecoder().decode(Skill.self, from: Data(contentsOf: file))
    }

    func save(_ skill: Skill) throws {
        try JSONEncoder().encode(skill).write(to: url(for: skill.task), options: .atomic)
    }

    func forget(_ task: String) throws { try FileManager.default.removeItem(at: url(for: task)) }

    func forgetAll() throws {
        try FileManager.default.removeItem(at: folder)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    private func url(for task: String) -> URL {
        folder.appending(path: skillKey(task).replacingOccurrences(of: " ", with: "-") + ".json")
    }
}
