import Foundation
import Looks
import Observation

/// Who can think for Freefall. The Mac asks them; `Provider` in mac/src/core/provider.rs knows how.
enum Provider: String, Codable, CaseIterable, Sendable {
    case claudePlan = "claude_plan", claudeKey = "claude_key", openAI = "openai", gemini, openRouter = "openrouter", xai, ollama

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

    /// The same where both Claudes stand beside each other.
    var title: String {
        switch self {
        case .claudePlan: localized("Claude aboneliğin")
        case .claudeKey: "Claude API"
        default: name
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
        /// How much it is to think, in the word of the Mac. One from before does not say it.
        var effort: String? = nil

        func isSameModel(as other: Choice) -> Bool { provider == other.provider && model == other.model }
    }

    struct Trial: Codable, Equatable, Sendable {
        let choice: Choice
        let right: Int
        let of: Int
        /// Until the first line of an answer, in the middle of all of them.
        let ms: Int
    }

    struct Row: Codable, Equatable, Sendable {
        let provider: Provider
        let hasKey: Bool
        let keyEnd: String?
        let models: [String]
        /// How much each of them can be told to think, in the words of the Mac: a newer one may know some that are not known here.
        var efforts: [String: [String]]? = nil
        let trial: Trial?
        /// It is being asked right now.
        let isBusy: Bool
        let trouble: String?

        func levels(of model: String) -> [ThinkingEffort] { efforts?[model]?.compactMap(ThinkingEffort.init) ?? [] }

        private enum CodingKeys: String, CodingKey {
            case provider, models, efforts, trial, trouble
            case hasKey = "has_key"
            case keyEnd = "key_end"
            case isBusy = "is_busy"
        }
    }

    /// What the owner does on the page, for the Mac.
    struct Wish: Encodable {
        enum Kind: String, Encodable {
            case key, list, use, effort
            case dropKey = "drop_key"
            case examine = "try"
        }

        let `do`: Kind
        var provider: Provider? = nil
        var model: String? = nil
        var key: String? = nil
        var effort: ThinkingEffort? = nil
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

    func keep(_ key: String, for provider: Provider) { onWish(Wish(do: .key, provider: provider, key: key)) }
    func dropKey(of provider: Provider) { onWish(Wish(do: .dropKey, provider: provider)) }
    func list(_ provider: Provider) { onWish(Wish(do: .list, provider: provider)) }
    func examine(_ model: String, of provider: Provider) { onWish(Wish(do: .examine, provider: provider, model: model)) }

    /// He sees at once that it has changed. The Mac tells after that who thinks, and that is the truth also if it is somebody else.
    func use(_ model: String, of provider: Provider) {
        used = Choice(provider: provider, model: model, effort: used?.effort)
        onWish(Wish(do: .use, provider: provider, model: model))
    }

    func think(_ effort: ThinkingEffort) {
        used?.effort = effort.rawValue
        onWish(Wish(do: .effort, effort: effort))
    }

    /// "Sonnet 5.6" for "claude-sonnet-5-6", "Haiku 4.5" for "claude-haiku-4-5-20251001". Others are called what their provider calls them.
    static func name(of model: String) -> String {
        guard model.hasPrefix("claude-") else { return model }
        let parts = model.split(separator: "-").dropFirst().filter { $0.count < 8 || Int($0) == nil }
        return "\(parts.first?.capitalized ?? "") \(parts.dropFirst().joined(separator: "."))"
    }
}
