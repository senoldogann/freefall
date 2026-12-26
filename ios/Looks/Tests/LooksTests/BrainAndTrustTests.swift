@testable import Looks
import Testing

@Suite("The pages Beyin and Ne kadar sorayım")
struct BrainAndTrustTests {
    private static let ollama = BrainOffer(id: "ollama", name: "Ollama", toWhom: "Ollama'ya", terms: .onMac, isClaude: false)
    private static let local = BrainModel(id: "example:8b", name: "example:8b")
    private static let good = BrainTrial(right: 7, of: 7, seconds: 1)

    @Test("a model in the cloud is never said to stay on the Mac", arguments: ["example:cloud", "example:120b-cloud"])
    func cloud(name: String) {
        let model = BrainModel(id: name, name: name)
        #expect(BrainState.Used(offer: Self.ollama, model: model, trial: nil).destination == "Ollama'ya gider")
        #expect(Self.ollama.warning(about: model) != nil)
        #expect(BrainState.Used(offer: Self.ollama, model: Self.local, trial: nil).destination == "Mac'inde kalır")
    }

    @Test("a model is used only after its examination")
    func steps() {
        #expect(step(.missing, model: nil, trial: nil, used: nil) == .giveKey)
        #expect(step(.kept(end: "4f2a"), model: nil, trial: nil, used: nil) == .nothing)
        #expect(step(.notNeeded, model: Self.local, trial: nil, used: nil) == .examine)
        #expect(step(.notNeeded, model: Self.local, trial: Self.good, used: nil) == .use)
        #expect(step(.notNeeded, model: Self.local, trial: Self.good, used: Self.local) == .nothing)
    }

    /// `rule` in mac/src/core/guard.rs
    @Test("the table says what the Mac does")
    func rules() {
        #expect(TrustMode.allCases.map(RiskyStep.reaching.answer) == [.asks, .asksIfUnsure, .goesAhead])
        #expect(TrustMode.allCases.map(RiskyStep.showing.answer) == [.asks, .asks, .goesAhead])
        #expect(TrustMode.allCases.map(RiskyStep.binding.answer) == [.asks, .asks, .asks])
    }

    private func step(_ key: ProviderState.Key, model: BrainModel?, trial: BrainTrial?, used: BrainModel?) -> ProviderState.Step {
        ProviderState(offer: Self.ollama, key: key, isBusy: false, models: [Self.local], model: model, trial: trial, used: used, trouble: nil, isMacThere: true).step
    }
}
