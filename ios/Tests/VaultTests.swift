import Foundation
import LocalAuthentication
import Looks
import Testing

@testable import Freefall

/// The vault with a made-up Keychain, a made-up face and made-up entries.
@MainActor
@Suite("The vault", .serialized)
struct VaultTests {
    /// What lies in the Keychain, and what his face says.
    @MainActor
    private final class Safe {
        var entries: [Vault.Entry] = []
        var values: [UUID: String] = [:]
        var secrets: Set<UUID> = []
        var looks = 0
        var isHe = true
        var isShut = false

        var shelf: VaultShelf {
            VaultShelf(
                entries: { [self] in try MainActor.assumeIsolated { if isShut { throw Vault.Trouble.notKept } else { return entries } } },
                list: { [self] all in try MainActor.assumeIsolated { if isShut { throw Vault.Trouble.notKept } else { entries = all } } },
                keep: { [self] value, id, isSecret in
                    MainActor.assumeIsolated {
                        values[id] = value
                        if isSecret { secrets.insert(id) }
                    }
                },
                value: { [self] id, _ in try MainActor.assumeIsolated { if let value = values[id] { return value } else { throw Vault.Trouble.gone } } },
                drop: { [self] id in MainActor.assumeIsolated { values[id] = nil } },
                face: { [self] _ in
                    looks += 1
                    return isHe ? LAContext() : nil
                }
            )
        }
    }

    private static let password = "Uydurma-Parola-41 "

    private func filled(_ safe: Safe) throws -> Vault {
        let vault = Vault(shelf: safe.shelf)
        try vault.save(VaultDraft(name: "Mercan Market", place: "https://www.Mercan.example/giris", values: ["kullanıcı adı": "deniz.ornek", "parola": Self.password]), kind: .login, in: nil, apps: [])
        try vault.save(VaultDraft(name: "Ev adresi", place: "", values: ["sokak": "Çınar Sokak 4", "şehir": " "]), kind: .address, in: nil, apps: [])
        return vault
    }

    @Test("the engine is told names, parts and places, and nothing that is in them")
    func wire() throws {
        let safe = Safe(), vault = try filled(safe)
        #expect(vault.wire == [
            .init(name: "Mercan Market", place: .host("mercan.example"), parts: [.init(name: "kullanıcı adı", is_secret: false), .init(name: "parola", is_secret: true)]),
            .init(name: "Ev adresi", place: nil, parts: [.init(name: "sokak", is_secret: false)]),
        ])
        let told = String(decoding: try JSONEncoder().encode(vault.wire), as: UTF8.self) + String(decoding: try JSONEncoder().encode(safe.entries), as: UTF8.self)
        #expect(told.contains(#"{"host":"mercan.example"}"#) && !["deniz.ornek", "Uydurma", "Sokak 4"].contains { told.contains($0) }, "\(told)")
        #expect(safe.secrets.map { safe.values[$0] } == [Self.password], "only the password lies behind his face, letter by letter")
    }

    @Test("a part leaves the vault once, for the request for which he has shown his face")
    func once() async throws {
        let safe = Safe(), vault = try filled(safe)
        #expect(vault.take("parola", of: "Mercan Market", for: "a1") == nil, "nobody has agreed yet")
        for entry in ["Mercan Market", "Ev adresi"] { #expect(try await vault.open(entry, for: "a1")) }
        #expect(vault.take("parola", of: "Mercan Market", for: "b2") == nil)
        #expect(vault.take("parola", of: "Mercan Market", for: "a1") == Self.password)
        #expect(vault.take("parola", of: "Mercan Market", for: "a1") == nil, "never a second time")
        #expect(vault.take("sokak", of: "Ev adresi", for: "a1") == "Çınar Sokak 4")
        vault.close()
        #expect(vault.take("kullanıcı adı", of: "Mercan Market", for: "a1") == nil)
        safe.isHe = false
        #expect(try await !vault.open("Mercan Market", for: "a1"))
        #expect(vault.take("parola", of: "Mercan Market", for: "a1") == nil)
    }

    @Test("what he leaves empty stays, what he changes or deletes is gone, and what cannot be read is not written over")
    func changed() async throws {
        let safe = Safe(), vault = try filled(safe), login = try #require(vault.entries.first)
        try vault.save(VaultDraft(name: "Mercan", place: "mercan.example", values: ["parola": "Yeni-Uydurma-7"]), kind: .login, in: login, apps: [])
        let kept = try await vault.values(of: try #require(vault.entries.first), why: "")
        #expect(kept == ["kullanıcı adı": "deniz.ornek", "parola": "Yeni-Uydurma-7"])
        #expect(!safe.values.values.contains(Self.password) && vault.entries.map(\.name) == ["Mercan", "Ev adresi"])
        safe.isShut = true
        vault.look()
        #expect(vault.wire.isEmpty)
        #expect(throws: Vault.Trouble.notKept) { try vault.save(VaultDraft(name: "Plaka", place: "", values: ["plaka": "00 AAA 00"]), kind: .plate, in: nil, apps: []) }
        safe.isShut = false
        vault.look()
        for entry in vault.entries { try vault.remove(entry) }
        #expect(safe.entries.isEmpty && safe.values.isEmpty)
    }

    @Test("an entry needs a name of its own, a place that is there, and something in it")
    func refused() throws {
        let vault = try filled(Safe()), apps = [(id: "fi.mercan", name: "Mercan")]
        let save = { (name: String, place: String, values: [String: String]) in try vault.save(VaultDraft(name: name, place: place, values: values), kind: .login, in: nil, apps: apps) }
        #expect(throws: Vault.Trouble.noName) { try save(" \" ", "a.example", ["parola": "x"]) }
        #expect(throws: Vault.Trouble.nameTaken) { try save("mercan market", "a.example", ["parola": "x"]) }
        #expect(throws: Vault.Trouble.noPlace) { try save("A", "", ["parola": "x"]) }
        #expect(throws: Vault.Trouble.noSuchApp("Mercn")) { try save("A", "Mercn", ["parola": "x"]) }
        #expect(throws: Vault.Trouble.empty) { try save("A", "a.example", [:]) }
        #expect(try Vault.place("mercan", among: apps) == .app(id: "fi.mercan", name: "Mercan"))
        #expect(try Vault.place("uye.mercan.example", among: apps) == .host("uye.mercan.example"))
    }

    @Test("values lie on this phone only and behind its passcode, a password behind his face as it is now")
    func protection() throws {
        let plain = try VaultShelf.protection(isSecret: false), secret = try VaultShelf.protection(isSecret: true)
        #expect(plain[kSecAttrAccessible] as! CFString == kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly && plain.count == 1)
        let control = String(describing: try #require(secret[kSecAttrAccessControl]))
        // as iOS writes it: accessible when unlocked with a passcode set, on this device, with the faces of today
        #expect(secret.count == 1 && control.contains("akpu") && control.contains("cbio"), "\(control)")
    }

    // MARK: with the agent

    private func wait(for what: Comment, _ isTrue: () -> Bool) async throws {
        for _ in 0..<300 where !isTrue() { try await Task.sleep(for: .milliseconds(50)) }
        try #require(isTrue(), what)
    }

    /// The page to sign in of an app, and what the tunnel was asked. Once the app of ours was sent for, it is in front.
    @MainActor
    private final class Hands {
        private(set) var asked: [String] = []
        private var front = "fi.mercan"
        private static let own = Bundle.main.bundleIdentifier!

        func work(_ op: String) -> String {
            asked.append(op)
            if op.hasPrefix(#"{"op":"is_locked""#) { return #"{"kind":"bool","value":false}"# }
            if op.hasPrefix(#"{"op":"go_to""#) { front = op.contains(Self.own) ? Self.own : "fi.mercan" }
            if op.hasPrefix(#"{"op":"read_front""#) { return page }
            return #"{"kind":"ok"}"#
        }

        private var page: String {
            let field = #"{"object":{"pid":7,"id":41,"is_app":false},"role":"password","label":"Parola","value":"","whole":null,"is_selected":false,"is_enabled":true,"is_focused":true,"is_web":false,"frame":{"x":20,"y":300,"width":400,"height":44}}"#
            return #"{"kind":"screen","screen":{"app":"Mercan","bundle_id":"\#(front)","frame":{"x":0,"y":0,"width":440,"height":956},"return_key":null,"keyboard_top":null,"return_object":null,"is_loading":false,"has_secret":true,"has_masked_number":false,"back":null,"items":[\#(field)],"skeleton":[]},"secrets":[],"is_still":true}"#
        }
    }

    /// One request that fills the password of an app, up to the question.
    private func asked(_ safe: Safe, _ work: (Hands, RehearsedModel) async throws -> Void) async throws {
        let assistant = Assistant.shared, here = assistant.here, hands = Hands()
        let model = try RehearsedModel(says: ["fill \"Parola\" \"Mercan\" \"parola\"\ndone \"Girdim.\"", "done \"Tamam.\"", "done \"Tamam.\""], after: .zero)
        let vault = Vault(shelf: safe.shelf)
        try vault.save(VaultDraft(name: "Mercan", place: "Mercan", values: ["parola": Self.password]), kind: .login, in: nil, apps: [(id: "fi.mercan", name: "Mercan")])
        let (isAlone, isReady, real, apps, before) = (here.isAlone, here.isReady, here.work, here.apps, assistant.vault)
        (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel, assistant.vault) = ({ true }, { true }, { hands.work($0) }, { #"[{"bundle_id":"fi.mercan","name":"Mercan","schemes":[]}]"# }, await model.address(), vault)
        defer {
            (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel, assistant.vault) = (isAlone, isReady, real, apps, nil, before)
            model.end()
        }
        assistant.ask("Mercan'a gir")
        try await wait(for: "the question") { assistant.vaultRequest != nil }
        #expect(assistant.vaultRequest == VaultRequest(question: "Mercan girişini yapayım mı?", place: "Mercan", parts: "parola", request: "Mercan'a gir"))
        try await work(hands, model)
        try await wait(for: "an end") { !assistant.phase.isBusy }
        try await wait(for: "the end of the agent") { here.request == nil }
        #expect(vault.take("parola", of: "Mercan", for: "any") == nil && !assistant.chats.all.contains { assistant.chats.book(of: $0.id).entries.contains { "\($0)".contains("Uydurma") } }, "a chat has names only")
    }

    @Test("after his face the tunnel gets the value once, and the engine never does")
    func agreed() async throws {
        let safe = Safe()
        try await asked(safe) { hands, _ in
            #expect(!hands.asked.contains { $0.contains("type_hidden") } && safe.looks == 0)
            Assistant.shared.answer(true)
            try await wait(for: "the field") { hands.asked.contains { $0.contains("type_hidden") } }
            let typed = hands.asked.filter { $0.contains("Uydurma") }
            #expect(typed.count == 1 && typed[0].contains(#""id":41"#) && safe.looks == 1, "\(typed)")
            #expect(!hands.asked.contains { $0.contains(#""op":"fill""#) }, "the tunnel has no vault")
        }
    }

    @Test("a press without his face is no yes, and his no leaves everything shut")
    func declined() async throws {
        let safe = Safe()
        safe.isHe = false
        try await asked(safe) { hands, _ in
            Assistant.shared.answer(true)
            try await wait(for: "a look") { safe.looks == 1 }
            try await Task.sleep(for: .milliseconds(100))
            #expect(Assistant.shared.vaultRequest != nil, "he may try once more")
            Assistant.shared.answer(false)
            try await wait(for: "an end") { !Assistant.shared.phase.isBusy }
            #expect(!hands.asked.contains { $0.contains("type_hidden") || $0.contains("Uydurma") })
        }
    }

    @Test("a phone that was locked after his yes gives nothing")
    func locked() async throws {
        let safe = Safe()
        try await asked(safe) { hands, _ in
            Assistant.shared.here.isReady = { false }
            Assistant.shared.answer(true)
            try await wait(for: "an end") { !Assistant.shared.phase.isBusy }
            #expect(!hands.asked.contains { $0.contains("Uydurma") })
        }
    }
}
