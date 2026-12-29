import Foundation
import Looks
import Testing

@testable import Freefall

/// Who thinks on the phone, with a made-up engine and a made-up Keychain: no key here is a real one, and nobody is asked.
@MainActor
@Suite("A key of his own")
struct OwnMindTests {
    /// Remembers what it was given.
    @MainActor
    private final class Bench {
        var answer = OwnMind.Answer.models(["claude-haiku-5-5", "claude-sonnet-5-6"], ["claude-sonnet-5-6": [.low, .high]])
        var kept: [Provider: Data] = [:]
        var isShut = false
        var lastRequest: OwnKeyState.Trouble?
        private(set) var asked: [(Provider, Data)] = []
        /// What happens while the provider is being asked.
        var meanwhile: () async -> Void = {}
        private(set) var inEngine: (Provider, Data)?
        let defaults: UserDefaults

        init() throws {
            defaults = try #require(UserDefaults(suiteName: "own-mind-\(UUID().uuidString)"))
        }

        func mind() -> OwnMind {
            OwnMind(
                engine: .init(
                    check: { provider, key in
                        await self.note(provider, key)
                        let answer = await self.answer
                        await self.meanwhile()
                        return answer
                    },
                    keep: { provider, key in MainActor.assumeIsolated { self.inEngine = (provider, key) }; return true },
                    drop: { MainActor.assumeIsolated { self.inEngine = nil } },
                    spent: { 42 },
                    trouble: { MainActor.assumeIsolated { self.lastRequest } }
                ),
                shelf: KeyShelf(
                    read: { provider in MainActor.assumeIsolated { self.isShut ? .refused : self.kept[provider].map { .found($0) } ?? .nothing } },
                    write: { provider, key in MainActor.assumeIsolated { self.isShut ? false : { self.kept[provider] = key; return true }() } },
                    delete: { provider in MainActor.assumeIsolated { self.kept[provider] = nil; return !self.isShut } }
                ),
                defaults: defaults
            )
        }

        private func note(_ provider: Provider, _ key: Data) { asked.append((provider, key)) }
    }

    @Test("a key that its provider takes is kept, and the model that everything was tried with thinks")
    func keeping() async throws {
        let bench = try Bench(), mind = bench.mind()
        #expect(!mind.canThink && mind.prepare() == nil)
        await mind.keep(typed: "  invented-1\n")
        #expect(bench.kept == [.claudeKey: Data("invented-1".utf8)] && mind.canThink && mind.trouble == nil)
        #expect(mind.prepare() == OwnMind.Wire(provider: .claudeKey, model: "claude-sonnet-5-6", effort: nil, request_cents: 50, day_cents: 500))
        #expect(bench.inEngine?.1 == Data("invented-1".utf8))
        // the next start finds it, and nothing of the key is among the settings
        #expect(bench.mind().canThink)
        let settings = bench.defaults.dictionaryRepresentation().values.compactMap { $0 as? Data }.map { String(decoding: $0, as: UTF8.self) }
        #expect(!settings.contains { $0.contains("invented-1") })
    }

    @Test("the engine tells how much each model can be told to think")
    func levels() {
        let line = #"{"type":"models","models":["a","b"],"efforts":{"a":["none","low","of tomorrow"]}}"#
        #expect(OwnMind.Answer(line: line) == .models(["a", "b"], ["a": [.none, .low]]))
        #expect(OwnMind.Answer(line: #"{"type":"models","models":["a"]}"#) == .models(["a"], [:]))
    }

    @Test("a key that is refused is not kept, and the page says why", arguments: [
        (#"{"type":"refused","kind":"status","status":401,"text":"x"}"#, OwnKeyState.Trouble.refused),
        (#"{"type":"refused","kind":"no_credit","status":402,"text":"x"}"#, .noCredit),
        (#"{"type":"refused","kind":"unreachable","status":null,"text":"x"}"#, .offline),
        (#"{"type":"refused","kind":"wait","status":429,"text":"Biraz sonra yeniden dene."}"#, .other("Biraz sonra yeniden dene.")),
    ])
    func refused(line: String, trouble: OwnKeyState.Trouble) async throws {
        let bench = try Bench(), mind = bench.mind()
        bench.answer = OwnMind.Answer(line: line)
        await mind.keep(typed: "invented-2")
        #expect(bench.kept.isEmpty && !mind.hasKey && mind.trouble == trouble)
    }

    @Test("each provider has its own key, and none is sent another's")
    func providers() async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-claude")
        bench.answer = .models(["grok-a", "grok-b"], ["grok-a": [.low, .high], "grok-b": [.low]])
        mind.choose(.xai)
        #expect(!mind.hasKey && bench.inEngine == nil && mind.prepare() == nil)
        await mind.keep(typed: "invented-xai")
        // nobody chose yet which of several is to think
        #expect(mind.hasKey && !mind.canThink && mind.prepare() == nil)
        mind.choose(model: "grok-a")
        mind.choose(effort: .high)
        #expect(mind.efforts == [.low, .high] && mind.prepare()?.effort == .high)
        // the next one cannot think so much
        mind.choose(model: "grok-b")
        #expect(mind.prepare()?.effort == nil)
        #expect(mind.prepare()?.model == "grok-b" && bench.inEngine?.0 == .xai && bench.inEngine?.1 == Data("invented-xai".utf8))
        #expect(bench.asked.allSatisfy { $0.1 == Data(($0.0 == .xai ? "invented-xai" : "invented-claude").utf8) })
        mind.choose(.claudeKey)
        #expect(mind.hasKey)
    }

    @Test("a deleted key is gone from the phone and from the engine")
    func dropping() async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-3")
        _ = mind.prepare()
        mind.dropKey()
        #expect(bench.kept.isEmpty && bench.inEngine == nil && !mind.canThink && mind.prepare() == nil)
    }

    @Test("what is thought with a deleted key ends, and a late answer about it says nothing about the next one")
    func replaced() async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-old")
        var ended = 0
        mind.onDrop = { ended += 1 }
        bench.answer = .refused(.refused)
        bench.meanwhile = {
            // while the old one is asked about he takes another
            bench.meanwhile = {}
            bench.answer = .models(["claude-sonnet-5-6"], [:])
            mind.dropKey()
            await mind.keep(typed: "invented-new")
        }
        await mind.lookAgain()
        #expect(ended == 1 && mind.trouble == nil && mind.canThink && bench.kept[.claudeKey] == Data("invented-new".utf8))
    }

    @Test("an account without money is told although its key is good, and no longer once another key is kept", arguments: [
        (#"{"kind":"no_credit","status":null}"#, OwnKeyState.Trouble?.some(.noCredit)), (#"{"kind":"status","status":401}"#, .refused), (#"{"kind":"status","status":529}"#, nil), (#"{"kind":"unreachable","status":null}"#, nil),
    ])
    func request(line: String, trouble: OwnKeyState.Trouble?) async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-7")
        bench.lastRequest = OwnKeyState.Trouble(ofRequest: line)
        await mind.lookAgain()
        #expect(mind.trouble == nil && mind.shownTrouble == trouble)
        bench.lastRequest = nil
        mind.look()
        #expect(mind.shownTrouble == nil)
    }

    @Test("a day that is used up is told, although the key is good")
    func spent() async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-6")
        #expect(!mind.isDaySpent)
        mind.limit(day: 45)
        #expect(mind.isDaySpent && mind.trouble == nil)
    }

    @Test("a key that could not be read before the first unlock is there after it")
    func afterTheFirstUnlock() throws {
        let bench = try Bench()
        bench.mind().choose(model: "some")
        (bench.kept[.claudeKey], bench.isShut) = (Data([1, 2, 3]), true)
        let mind = bench.mind()
        #expect(!mind.canThink)
        bench.isShut = false
        mind.look()
        #expect(mind.canThink && bench.kept == [.claudeKey: Data([1, 2, 3])] && bench.asked.isEmpty)
    }

    @Test("a Keychain that is shut neither loses the key nor claims that one was kept")
    func shut() async throws {
        let bench = try Bench(), mind = bench.mind()
        await mind.keep(typed: "invented-4")
        bench.isShut = true
        mind.look()
        #expect(mind.hasKey && mind.prepare() == nil && bench.inEngine == nil)
        mind.dropKey()
        #expect(mind.hasKey && mind.trouble != nil)
        let another = try Bench(), new = another.mind()
        another.isShut = true
        await new.keep(typed: "invented-5")
        #expect(!new.hasKey && new.trouble != nil)
    }
}
