import Foundation
import Testing

@testable import Looks

@Suite("Brain sheet state, filtering, efforts and marks")
struct BrainSheetTests {
    private static let providers: [BrainProvider] = [
        BrainProvider(
            id: "claude",
            name: "Claude",
            access: .ready,
            models: [
                BrainChoice(id: "opus", providerID: "claude", name: "Claude Opus", note: nil, isRecommended: true, efforts: [.low, .medium, .high, .max]),
                BrainChoice(id: "haiku", providerID: "claude", name: "Claude Haiku", note: nil, isRecommended: false, efforts: []),
            ]
        ),
        BrainProvider(
            id: "openai",
            name: "OpenAI",
            access: .ready,
            models: [
                BrainChoice(id: "gpt", providerID: "openai", name: "GPT-5.4", note: nil, isRecommended: true, efforts: [.low, .medium]),
            ]
        ),
        BrainProvider(id: "xai", name: "xAI", access: .needsKey, models: []),
    ]

    @Test("available efforts follow only what the chosen model offers")
    func effortsFollowModel() {
        let opusKey = BrainModelKey(providerID: "claude", modelID: "opus")
        let haikuKey = BrainModelKey(providerID: "claude", modelID: "haiku")
        let gptKey = BrainModelKey(providerID: "openai", modelID: "gpt")

        let withOpus = BrainSheetState(providers: Self.providers, selected: opusKey, favorites: [opusKey], rail: .favorites, search: "", effort: .max, trust: .smart, fullTrustEnd: nil, alone: .switchable(.off))
        #expect(withOpus.availableEfforts == [.low, .medium, .high, .max])
        #expect(withOpus.effectiveEffort == .max)

        var withHaiku = withOpus
        withHaiku.selected = haikuKey
        #expect(withHaiku.availableEfforts.isEmpty)
        #expect(withHaiku.effectiveEffort == nil)

        var withGPT = withOpus
        withGPT.selected = gptKey
        #expect(withGPT.availableEfforts == [.low, .medium])
        #expect(withGPT.effectiveEffort == nil)
    }

    @Test("favorites rail and provider rail filter cleanly, and search finds across all ready providers with favorites first")
    func railsAndSearch() {
        let opusKey = BrainModelKey(providerID: "claude", modelID: "opus")
        let gptKey = BrainModelKey(providerID: "openai", modelID: "gpt")
        let state = BrainSheetState(providers: Self.providers, selected: opusKey, favorites: [gptKey], rail: .favorites, search: "", effort: nil, trust: .ask, fullTrustEnd: nil, alone: .switchable(.off))

        #expect(state.visibleModels.map(\.key) == [gptKey])
        #expect(state.showsProviderOnRows)
        #expect(state.showsSelectedInOptionsHeader)

        var claudeRail = state
        claudeRail.rail = .provider("claude")
        #expect(claudeRail.visibleModels.map(\.id) == ["opus", "haiku"])
        #expect(!claudeRail.showsProviderOnRows)
        #expect(!claudeRail.showsSelectedInOptionsHeader)

        var needsKeyRail = state
        needsKeyRail.rail = .provider("xai")
        #expect(needsKeyRail.visibleModels.isEmpty)

        var searching = claudeRail
        searching.search = "gpt"
        #expect(searching.visibleModels.map(\.key) == [gptKey])
        #expect(searching.showsProviderOnRows)
    }

    @Test("provider marks use Simple Icons assets where available and two-letter monograms otherwise")
    func providerMarks() {
        #expect(ProviderMark.kind(for: "claude", name: "Claude") == .asset("mark.claude"))
        #expect(ProviderMark.kind(for: "gemini", name: "Gemini") == .asset("mark.gemini"))
        #expect(ProviderMark.kind(for: "openrouter", name: "OpenRouter") == .asset("mark.openrouter"))
        #expect(ProviderMark.kind(for: "ollama", name: "Ollama") == .asset("mark.ollama"))
        #expect(ProviderMark.kind(for: "openai", name: "OpenAI") == .monogram("OA"))
        #expect(ProviderMark.kind(for: "xai", name: "xAI") == .monogram("xA"))
        #expect(ProviderMark.kind(for: "other", name: "Mistral AI") == .monogram("MA"))
    }
}
