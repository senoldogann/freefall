import Looks
import SwiftUI

/// The page "Beyin" in every state worth a look. All names and texts are made up.
@MainActor
enum BrainSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("brain", bar: .back) { BrainScreen(state: usual) },
            PageSample("brain-full", bar: .back) { BrainScreen(state: full) },
            PageSample("brain-away", bar: .back) { BrainScreen(state: BrainState(isMacThere: false, used: nil, rows: rows { _ in .nothing })) },
            provider("brain-plan", state(plan, .notNeeded, claudes, sonnet, good, used: sonnet)),
            provider("brain-key", state(openAI, .missing, [], nil, nil, used: nil)),
            provider("brain-refused", ProviderState(offer: openAI, key: .missing, isBusy: false, models: [], model: nil, trial: nil, used: nil, trouble: "OpenAI bu anahtarı kabul etmedi. Doğru kopyaladığına bak.", isMacThere: true)),
            provider("brain-checking", ProviderState(offer: openAI, key: .missing, isBusy: true, models: [], model: nil, trial: nil, used: nil, trouble: nil, isMacThere: true)),
            provider("brain-untried", state(openAI, .kept(end: "4f2a"), many, many[1], nil, used: nil)),
            provider("brain-examining", ProviderState(offer: openAI, key: .kept(end: "4f2a"), isBusy: true, models: many, model: many[1], trial: nil, used: nil, trouble: nil, isMacThere: true)),
            provider("brain-poor", state(ollama, .notNeeded, local, local[0], poor, used: nil)),
            provider("brain-cloud", state(ollama, .notNeeded, local, local[1], good, used: local[0])),
            PageSample("brain-models", bar: .back) { ModelsScreen(offer: ollama, models: many + local, chosen: many[1].id, words: "", choose: { _ in }) },
            PageSample("brain-no-model", bar: .back) { ModelsScreen(offer: openAI, models: many, chosen: nil, words: "llama", choose: { _ in }) },
        ]
    }

    private static func provider(_ name: String, _ state: ProviderState) -> PageSample {
        PageSample(name, bar: .back) { ProviderScreen(state: state, key: .constant(name == "brain-key" ? "invented" : ""), actions: .none) }
    }

    private static func state(_ offer: BrainOffer, _ key: ProviderState.Key, _ models: [BrainModel], _ model: BrainModel?, _ trial: BrainTrial?, used: BrainModel?) -> ProviderState {
        ProviderState(offer: offer, key: key, isBusy: false, models: models, model: model, trial: trial, used: used, trouble: nil, isMacThere: true)
    }

    private static let usual = BrainState(isMacThere: true, used: BrainState.Used(offer: plan, model: sonnet, trial: good), rows: rows { _ in .nothing })

    /// Everybody was tried, one is in trouble, and the longest name thinks.
    private static let full = BrainState(isMacThere: true, used: BrainState.Used(offer: openRouter, model: many[2], trial: poor), rows: rows { id in
        switch id {
        case "claude_plan": .examined(good)
        case "claude_key": .hasKey
        case "openai": .trouble
        case "gemini": .busy
        case "ollama": .examined(poor)
        default: .nothing
        }
    })

    private static func rows(_ standing: (BrainOffer.ID) -> BrainState.Row.Standing) -> [BrainState.Row] {
        [plan, claude, openAI, gemini, openRouter, xai, ollama].map { BrainState.Row(offer: $0, standing: standing($0.id)) }
    }

    private static let plan = BrainOffer(id: "claude_plan", name: "Claude", toWhom: "Claude'a", terms: .plan, isClaude: true)
    private static let claude = BrainOffer(id: "claude_key", name: "Claude", toWhom: "Claude'a", terms: .key, isClaude: true)
    private static let openAI = BrainOffer(id: "openai", name: "OpenAI", toWhom: "OpenAI'ye", terms: .key, isClaude: false)
    private static let gemini = BrainOffer(id: "gemini", name: "Gemini", toWhom: "Gemini'ye", terms: .key, isClaude: false)
    private static let openRouter = BrainOffer(id: "openrouter", name: "OpenRouter", toWhom: "OpenRouter'a", terms: .key, isClaude: false)
    private static let xai = BrainOffer(id: "xai", name: "xAI", toWhom: "xAI'ye", terms: .key, isClaude: false)
    private static let ollama = BrainOffer(id: "ollama", name: "Ollama", toWhom: "Ollama'ya", terms: .onMac, isClaude: false)

    private static let sonnet = BrainModel(id: "claude-sonnet-5-6", name: "Sonnet 5.6")
    private static let claudes = [sonnet, BrainModel(id: "claude-haiku-5-5", name: "Haiku 5.5"), BrainModel(id: "claude-opus-5-6", name: "Opus 5.6")]
    private static let many = ["example-large", "example-large-mini-2026-11-20", "somebody/example-instruct-extended-128k:free"].map { BrainModel(id: $0, name: $0) }
    private static let local = ["example:8b", "example-large:cloud"].map { BrainModel(id: $0, name: $0) }

    private static let good = BrainTrial(right: 7, of: 7, seconds: 1.06)
    private static let poor = BrainTrial(right: 3, of: 7, seconds: 4.8)
}
