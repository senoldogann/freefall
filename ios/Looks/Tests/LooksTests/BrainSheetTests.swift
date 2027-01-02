import Foundation
import SwiftUI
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

    /// Under the names that the Mac gives them. "claude" had a mark here for a day, while the phone asked for "claude_plan" and showed two letters.
    @MainActor
    @Test("every provider that can be chosen has its own mark", arguments: ["claude_plan", "claude_key", "openai", "gemini", "openrouter", "xai", "ollama"])
    func providerMarks(id: String) throws {
        guard case .asset = ProviderMark.kind(for: id, name: "Any") else {
            Issue.record("\(id) has no mark")
            return
        }
        // SwiftUI's renderer now and then returns an empty picture (`GlyphTests`)
        let inks = try (0..<3).map { _ in try ink(of: ProviderMark(id: id, name: "Any", size: 32)) }
        #expect(inks.max() ?? 0 > 8_000, "\(id) is drawn as nothing: \(inks)")
    }

    /// How much of its 32 by 32 fields it covers, from 0 to 255 each.
    @MainActor
    private func ink(of mark: ProviderMark) throws -> Int {
        let image = try #require(ImageRenderer(content: mark).cgImage)
        let context = try #require(CGContext(data: nil, width: 32, height: 32, bitsPerComponent: 8, bytesPerRow: 32, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue))
        context.draw(image, in: CGRect(x: 0, y: 0, width: 32, height: 32))
        return UnsafeRawBufferPointer(start: try #require(context.data), count: 32 * 32).reduce(0) { $0 + Int($1) }
    }

    @Test("one without a mark gets two letters")
    func letters() { #expect(ProviderMark.kind(for: "other", name: "Mistral AI") == .monogram("MA")) }

    @Test("what a provider says stands where its models would, and a Mac is always told how much to think")
    func notesAndLevels() {
        let silent = BrainProvider(id: "ollama", name: "Ollama", access: .ready, models: [], note: "Kapalı")
        var state = BrainSheetState(providers: Self.providers + [silent], selected: BrainModelKey(providerID: "claude", modelID: "opus"), favorites: [], rail: .provider("ollama"), search: "", effort: .low, trust: .smart, fullTrustEnd: nil, alone: .switchable(.off))
        #expect(state.activeProvider?.note == "Kapalı")
        #expect(state.effortChoices == [nil, .low, .medium, .high, .max])
        state.hasAutomaticEffort = false
        #expect(state.effortChoices == [.low, .medium, .high, .max])
    }
}
