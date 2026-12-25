import Foundation
import Observation

/// Who can think for Freefall. The Mac asks them; `Provider` in mac/src/core/provider.rs knows how.
enum Provider: String, Codable, CaseIterable, Identifiable, Sendable {
    case claudePlan = "claude_plan", claudeKey = "claude_key", openAI = "openai", gemini, openRouter = "openrouter", xai, ollama

    var id: Self { self }

    var name: String {
        switch self {
        case .claudePlan, .claudeKey: "Claude"
        case .openAI: "OpenAI"
        case .gemini: "Gemini"
        case .openRouter: "OpenRouter"
        case .xai: "xAI"
        case .ollama: "Ollama"
        }
    }

    var needsKey: Bool { self != .claudePlan && self != .ollama }

    /// Where the owner gets a key.
    var keys: URL? {
        switch self {
        case .claudePlan, .ollama: nil
        case .claudeKey: URL(string: "https://platform.claude.com/settings/keys")
        case .openAI: URL(string: "https://platform.openai.com/api-keys")
        case .gemini: URL(string: "https://aistudio.google.com/apikey")
        case .openRouter: URL(string: "https://openrouter.ai/settings/keys")
        case .xai: URL(string: "https://console.x.ai")
        }
    }
}

/// Who thinks, who else could, and how well each did, as the Mac told it last.
@MainActor
@Observable
final class Brains {
    struct Choice: Codable, Equatable, Sendable {
        let provider: Provider
        let model: String
    }

    struct Trial: Codable, Equatable, Sendable {
        let choice: Choice
        let right: Int
        let of: Int
        /// Until the first line of an answer, in the middle of all of them.
        let ms: Int
    }

    struct Row: Codable, Equatable, Identifiable, Sendable {
        let provider: Provider
        let hasKey: Bool
        let keyEnd: String?
        let models: [String]
        let trial: Trial?
        /// It is being asked right now.
        let isBusy: Bool
        let trouble: String?

        var id: Provider { provider }

        private enum CodingKeys: String, CodingKey {
            case provider, models, trial, trouble
            case hasKey = "has_key"
            case keyEnd = "key_end"
            case isBusy = "is_busy"
        }
    }

    /// What the owner does on the page, for the Mac.
    struct Wish: Encodable {
        enum Kind: String, Encodable {
            case key, list, use
            case dropKey = "drop_key"
            case examine = "try"
        }

        let `do`: Kind
        let provider: Provider
        let model: String?
        let key: String?
    }

    private(set) var used: Choice?
    private(set) var rows: [Row] = []

    /// Takes what the owner wants to the Mac.
    @ObservationIgnored var onWish: (Wish) -> Void = { _ in }

    func show(_ used: Choice?, _ rows: [Row]) {
        self.used = used
        self.rows = rows
    }

    func row(of provider: Provider) -> Row? { rows.first { $0.provider == provider } }

    func keep(_ key: String, for provider: Provider) { onWish(Wish(do: .key, provider: provider, model: nil, key: key)) }
    func dropKey(of provider: Provider) { onWish(Wish(do: .dropKey, provider: provider, model: nil, key: nil)) }
    func list(_ provider: Provider) { onWish(Wish(do: .list, provider: provider, model: nil, key: nil)) }
    func examine(_ model: String, of provider: Provider) { onWish(Wish(do: .examine, provider: provider, model: model, key: nil)) }
    func use(_ model: String, of provider: Provider) { onWish(Wish(do: .use, provider: provider, model: model, key: nil)) }

    /// "Sonnet 5.6" for "claude-sonnet-5-6". Others are called what their provider calls them.
    static func name(of model: String) -> String {
        guard model.hasPrefix("claude-") else { return model }
        let parts = model.split(separator: "-").dropFirst()
        return "\(parts.first?.capitalized ?? "") \(parts.dropFirst().joined(separator: "."))"
    }
}
