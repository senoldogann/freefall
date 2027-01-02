import Foundation
import Looks
import Testing

@testable import Freefall

@MainActor
@Suite("Who thinks on the Mac")
struct BrainsTests {
    /// He saw nothing change for a day: the Mac refused without a word whatever it had not examined, and the app waited for it.
    @Test("a choice stands there at once and goes to the Mac as he made it, and the Mac has the last word")
    func choice() throws {
        let brains = Brains(), encoder = JSONEncoder(), sonnet = Brains.Choice(provider: .claudePlan, model: "claude-sonnet-5-6", effort: "low")
        encoder.outputFormatting = .sortedKeys
        var sent: [String] = []
        brains.onWish = { sent.append((try? encoder.encode($0)).map { String(decoding: $0, as: UTF8.self) } ?? "nothing") }
        brains.show(sonnet, [])
        brains.use("claude-opus-5-6", of: .claudePlan)
        #expect(brains.used == .init(provider: .claudePlan, model: "claude-opus-5-6", effort: "low"))
        brains.think(.high)
        #expect(brains.used?.effort == "high")
        #expect(sent == [#"{"do":"use","model":"claude-opus-5-6","provider":"claude_plan"}"#, #"{"do":"effort","effort":"high"}"#])
        brains.show(sonnet, [])
        #expect(brains.used == sonnet)
    }

    @Test("the levels of each model are read, one that is not known here is left out, and a Mac from before tells none")
    func levels() throws {
        let row = { (more: String) in try JSONDecoder().decode(Brains.Row.self, from: Data(#"{"provider":"claude_plan","has_key":false,"models":["claude-opus-5-6","claude-haiku-4-5-20251001"],"is_busy":false\#(more)}"#.utf8)) }
        let now = try row(#","efforts":{"claude-opus-5-6":["low","medium","ultra","max"]}"#)
        #expect(now.levels(of: "claude-opus-5-6") == [.low, .medium, .max])
        #expect(now.levels(of: "claude-haiku-4-5-20251001").isEmpty)
        #expect(try row("").levels(of: "claude-opus-5-6").isEmpty)
        #expect(try JSONDecoder().decode(Brains.Choice.self, from: Data(#"{"provider":"claude_plan","model":"claude-sonnet-5-6","takes_effort":true}"#.utf8)).effort == nil)
    }

    @Test("a model is called as its makers call it, without the day on which it was made")
    func names() {
        #expect(["claude-opus-5-6", "claude-haiku-4-5-20251001", "claude-fable-5", "gpt-6.3"].map(Brains.name) == ["Opus 5.6", "Haiku 4.5", "Fable 5", "gpt-6.3"])
    }

    /// The package knows marks by name and the app knows providers, and for a day the two did not fit together.
    @Test("every provider has its own mark", arguments: Provider.allCases)
    func mark(provider: Provider) {
        guard case .asset = ProviderMark.kind(for: provider.rawValue, name: provider.name) else {
            Issue.record("\(provider.rawValue) has no mark")
            return
        }
    }
}
