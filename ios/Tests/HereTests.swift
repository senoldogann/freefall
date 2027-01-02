import CryptoKit
import Foundation
import Testing

@testable import Freefall

/// The agent inside the app, with made-up hands and a made-up model: no Mac, no phone, no key.
@MainActor
@Suite("The agent in the app", .serialized)
struct HereTests {
    private let assistant = Assistant.shared

    private func wait(for what: Comment, _ isTrue: () -> Bool) async throws {
        // what takes a tenth of a second here took more than 15 s once on a busy machine of GitHub (2026-12-29)
        for _ in 0..<1200 where !isTrue() { try await Task.sleep(for: .milliseconds(50)) }
        try #require(isTrue(), "\(what): \(assistant.phase), \(assistant.status)")
    }

    /// What the tunnel would say, and what it was asked.
    @MainActor
    private final class Hands {
        private(set) var asked: [String] = []
        private static let screen = #"{"kind":"screen","screen":{"app":"Notes","bundle_id":"com.apple.mobilenotes","frame":{"x":0,"y":0,"width":440,"height":956},"return_key":null,"keyboard_top":null,"return_object":null,"is_loading":false,"has_secret":false,"has_masked_number":false,"back":null,"items":[],"skeleton":[]},"secrets":[],"is_still":true}"#

        func work(_ op: String) -> String {
            asked.append(op)
            if op.hasPrefix(#"{"op":"is_locked""#) { return #"{"kind":"bool","value":false}"# }
            if op.hasPrefix(#"{"op":"read_front""#) { return Self.screen }
            if op.hasPrefix(#"{"op":"perform""#) { return #"{"kind":"bool","value":true}"# }
            return #"{"kind":"ok"}"#
        }
    }

    /// Lends the agent these hands for as long as `work` takes.
    private func with(_ hands: Hands, model: String?, _ work: () async throws -> Void) async throws {
        let here = assistant.here
        let (isAlone, isReady, real, apps) = (here.isAlone, here.isReady, here.work, here.apps)
        (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = ({ true }, { true }, { hands.work($0) }, { #"[{"bundle_id":"com.apple.mobilenotes","name":"Notes","schemes":[]}]"# }, model)
        defer { (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = (isAlone, isReady, real, apps, nil) }
        try await work()
    }

    @Test("where a Mac may have been paired nothing is begun, or both would press on one screen")
    func notAlone() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.here.isAlone = { false }
            let beginning = await assistant.here.begin(Errand(text: "Telefonu kilitle", isCalled: true, byPhrase: false), mode: .smart)
            #expect(beginning == .notAlone && hands.asked.isEmpty && assistant.here.request == nil)
        }
    }

    @Test("a request with an attachment is read first, then done and kept like any other, and never goes to a Mac")
    func attachments() async throws {
        let hands = Hands(), model = try RehearsedModel(says: ["Fişte 84,50 yazıyor", #"answer "Deneme yanıtı.""#], after: .zero)
        defer { model.end() }
        let address = try #require(await model.address())
        try await with(hands, model: address) {
            let attachment = Attachment(pictures: [Data([255, 216, 1])], text: "")
            assistant.ask("Saat kaç", with: attachment, in: UUID())
            try await wait(for: "the look at it") { assistant.status == "Eki inceliyorum" || !assistant.phase.isBusy }
            try await wait(for: "an answer") { !assistant.phase.isBusy && assistant.here.request == nil }
            #expect(assistant.status == "Deneme yanıtı." && model.questions == 2 && !hands.asked.isEmpty)
            #expect(assistant.chats.last == Here.Before(words: "Saat kaç", answer: "Deneme yanıtı."))
            assistant.here.isReady = { false }
            assistant.ask("Bunu not al", with: attachment, in: UUID())
            try await wait(for: "a refusal") { !assistant.phase.isBusy }
            assistant.here.isReady = { true }
            assistant.here.isAlone = { false }
            assistant.ask("Bunu not al", with: attachment, in: UUID())
            try await wait(for: "a refusal") { !assistant.phase.isBusy }
            #expect(assistant.status == Assistant.needsPhone && model.questions == 2)
        }
    }

    @Test("what needs no thought is done without a Mac")
    func known() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status), asked: \(hands.asked)")
            #expect(hands.asked.count { $0.hasPrefix(#"{"op":"perform""#) } == 1, "\(hands.asked)")
            #expect(assistant.chats.last?.words == "Telefonu kilitle")
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    @Test("what needs a thought is told as before while nobody thinks here")
    func unknown() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .failed && assistant.status.contains("Mac") && hands.asked.isEmpty)
        }
    }

    @Test("whoever wants no Mac hears what is missing here, and no Mac is waited for")
    func alone() async throws {
        let hands = Hands(), here = assistant.here
        defer { assistant.rehearseAlone(.no) }
        try await with(hands, model: nil) {
            assistant.rehearseAlone(Alone(isOn: true, hasMacHeard: true))
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .failed && assistant.status == Alone.Lack.thought.text, "\(assistant.status)")
            here.isReady = { false }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.status == Alone.Lack.hands.text, "\(assistant.status)")
            // it has been told, and may still be pressing
            here.isAlone = { false }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.status == Alone.Lack.macStillThere.text && hands.asked.isEmpty, "\(assistant.status)")
        }
    }

    @Test("without a way into the phone the Mac is not sent away, and it can always be had back")
    func switching() {
        defer { assistant.rehearseAlone(.no) }
        #expect(assistant.whyNotAlone != nil)
        assistant.leaveMac()
        #expect(!assistant.alone.isOn)
        assistant.rehearseAlone(Alone(isOn: true, hasMacHeard: false))
        // no Mac has heard it, so the page does not say that all is done
        guard case .beginning = assistant.shownAlone else { Issue.record("\(assistant.shownAlone)"); return }
        #expect(Alone.load() == assistant.alone)
        assistant.takeMacBack()
        #expect(Alone.load() == .no)
    }

    @Test("what he looks at is read while he speaks, and not again once he is done")
    func readAhead() async throws {
        let hands = Hands(), here = assistant.here, model = try RehearsedModel(says: [#"answer "Bu sayfa boş.""#], after: .zero)
        defer { model.end() }
        let reads = { hands.asked.count { $0.hasPrefix(#"{"op":"read_front""#) } }
        try await with(hands, model: await model.address()) {
            here.listens(mode: .smart)
            try await wait(for: "a look") { reads() == 1 }
            let beginning = await here.begin(Errand(text: "Bu sayfada ne yazıyor", isCalled: true, byPhrase: false), mode: .smart)
            #expect(beginning == .begun)
            try await wait(for: "the end of the agent") { here.request == nil }
            #expect(model.questions == 1 && reads() == 1, "asked: \(hands.asked)")
        }
    }

    @Test("the app he names opens once while he speaks, and only where no Mac does that")
    func openedAhead() async throws {
        let hands = Hands(), here = assistant.here
        let opened = { hands.asked.count { $0.hasPrefix(#"{"op":"open","bundle_id":"com.apple.mobilenotes""#) } }
        try await with(hands, model: nil) {
            here.isAlone = { false }
            here.listens(mode: .smart)
            here.hears("Notlar'da", mode: .smart)
            try await Task.sleep(for: .milliseconds(200))
            #expect(hands.asked.isEmpty)
            here.isAlone = { true }
            here.listens(mode: .smart)
            here.hears("Notlar'da", mode: .smart)
            try await wait(for: "the app") { opened() == 1 }
            here.hears("Notlar'da yeni bir", mode: .smart)
            try await Task.sleep(for: .milliseconds(200))
            #expect(opened() == 1, "\(hands.asked)")
        }
    }

    @Test("nothing that was begun for a sentence is left for the next one")
    func nothingLeft() async throws {
        let hands = Hands(), here = assistant.here
        let count = { (op: String) in hands.asked.count { $0.hasPrefix(#"{"op":"\#(op)""#) } }
        try await with(hands, model: nil) {
            // the hands are slow, and he takes it back while the first look goes on: the app that waits behind it stays closed
            here.work = { op in
                let reply = hands.work(op)
                try? await Task.sleep(for: .milliseconds(150))
                return reply
            }
            here.listens(mode: .smart)
            try await wait(for: "a look") { count("read_front") == 1 }
            here.hears("Notlar'da", mode: .smart)
            try await Task.sleep(for: .milliseconds(50))
            here.forget()
            try await Task.sleep(for: .milliseconds(400))
            #expect(count("open") == 0, "\(hands.asked)")
            // what is written next does not begin with the page of that sentence
            let model = try RehearsedModel(says: [#"answer "Bu sayfa boş.""#], after: .zero)
            defer { model.end() }
            here.rehearsedModel = await model.address()
            here.listens(mode: .smart)
            try await wait(for: "a look") { count("read_front") == 2 }
            try await Task.sleep(for: .milliseconds(200))
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(count("read_front") == 3, "\(hands.asked)")
            try await wait(for: "the end of the agent") { here.request == nil }
        }
    }

    @Test("what he says is understood before he is done")
    func understoodAhead() async throws {
        let hands = Hands(), here = assistant.here, onKnown = here.onKnown
        defer { here.onKnown = onKnown }
        var known: [String] = []
        here.onKnown = { known.append($0) }
        try await with(hands, model: nil) {
            here.hears("Telefonu", mode: .smart)
            here.hears("Telefonu kilitle", mode: .smart)
            try await wait(for: "a word") { !known.isEmpty }
            #expect(known == ["Telefonu kilitle"] && !hands.asked.contains { $0.hasPrefix(#"{"op":"perform""#) }, "\(known), asked: \(hands.asked)")
        }
    }

    @Test("a model that takes longer than anybody waits for a Mac is waited for, and answers once")
    func slowThought() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Bu sayfa boş.""#], after: .seconds(9))
        defer { model.end() }
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await Task.sleep(for: .seconds(8.5))
            #expect(assistant.phase == .working && !assistant.status.contains("Mac"), "\(assistant.status)")
            try await wait(for: "an answer") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Bu sayfa boş.", "\(assistant.status)")
            // his next words may be about it
            #expect(assistant.chats.last == Here.Before(words: "Bu sayfada ne yazıyor", answer: "Bu sayfa boş."))
            #expect(model.questions == 1)
        }
    }

    @Test("before the app comes forward the tunnel looks at the app he is in, and he does not wait for a reader that hangs")
    func looksBehind() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.lookBehind()
            await assistant.hasLookedBehind()
            #expect(hands.asked.count == 1 && hands.asked.first?.hasPrefix(#"{"op":"read_front""#) == true)
            assistant.here.work = { _ in
                try? await Task.sleep(for: .seconds(3))
                return ""
            }
            assistant.lookBehind()
            let start = ContinuousClock.now
            await assistant.hasLookedBehind()
            #expect(ContinuousClock.now - start < .seconds(2))
            try await Task.sleep(for: .seconds(3))
        }
    }

    @Test("what he asks for meanwhile ends nothing: it waits in the line and begins after it")
    func inLine() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Birinci bitti.""#, #"answer "İkinci bitti.""#], after: .seconds(2))
        defer { model.end() }
        let first = UUID(), second = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: first)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.ask("Öbür sayfada ne yazıyor", with: nil, in: second)
            try await wait(for: "a place in the line") { if case .waitingForPhone? = chats.standing[second] { true } else { false } }
            #expect(assistant.phase == .working && assistant.heard == "Bu sayfada ne yazıyor" && chats.request(in: first) != nil, "\(assistant.phase), \(assistant.heard)")
            try await wait(for: "both answers") { chats.before(in: second).last?.answer == "İkinci bitti." }
            #expect(chats.before(in: first).map(\.answer) == ["Birinci bitti."] && model.questions == 2 && chats.standing.isEmpty)
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    @Test("what the phone does by itself is told at once, and what was under way goes on behind it")
    func besides() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Bitti işte.""#], after: .seconds(4))
        defer { model.end() }
        let long = UUID(), short = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: long)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.ask("saat kaç", with: nil, in: short)
            try await wait(for: "the time") { chats.before(in: short).last?.answer.hasPrefix("Saat") == true }
            #expect(chats.request(in: long) != nil && assistant.here.request != nil, "it goes on")
            try await wait(for: "the answer") { chats.before(in: long).last?.answer == "Bitti işte." }
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    @Test("two requests that are written one right after the other are done once each, in their own chats")
    func oneAfterTheOther() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Bu sayfa boş.""#], after: .zero)
        defer { model.end() }
        let first = UUID(), second = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("saat kaç", with: nil, in: first)
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: second)
            try await wait(for: "both answers") { !chats.before(in: first).isEmpty && !chats.before(in: second).isEmpty }
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
            #expect(chats.before(in: first).map(\.words) == ["saat kaç"] && chats.before(in: second).map(\.answer) == ["Bu sayfa boş."] && model.questions == 1)
        }
    }

    @Test("with something added it is a request of its own, also where another one is under way")
    func addedToWork() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Birinci.""#, "Fişte 84,50 yazıyor", #"answer "İkinci.""#], after: .seconds(1))
        defer { model.end() }
        let chat = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: chat)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.write("Fişte ne yazıyor", with: Attachment(pictures: [Data([255, 216, 1])], text: ""), in: chat)
            let other = try #require(chats.all.first?.id)
            try await wait(for: "both answers") { !chats.before(in: chat).isEmpty && !chats.before(in: other).isEmpty }
            #expect(other != chat && chats.before(in: chat).map(\.answer) == ["Birinci."] && chats.before(in: other).map(\.answer) == ["İkinci."])
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
        }
    }

    @Test("a chat that waits in the line can be stopped without the one before it")
    func outOfLine() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Tek cevap.""#], after: .seconds(2))
        defer { model.end() }
        let first = UUID(), second = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: first)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.ask("Öbür sayfada ne yazıyor", with: nil, in: second)
            try await wait(for: "a place in the line") { chats.request(in: second) != nil && chats.standing[second] != nil }
            assistant.stop(in: second)
            #expect(chats.standing[second] == nil && chats.before(in: second).last?.answer == "Durdurdun.")
            try await wait(for: "the answer") { chats.before(in: first).last?.answer == "Tek cevap." }
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
            #expect(model.questions == 1)
        }
    }

    @Test("what he writes into a chat in which something is under way reaches whoever is at it, and ends nothing")
    func intoTheWork() async throws {
        let hands = Hands(), model = try RehearsedModel(says: ["look", #"answer "Kısa anlattım.""#], after: .seconds(1))
        defer { model.end() }
        let chat = UUID(), chats = assistant.chats
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfayı anlat", with: nil, in: chat)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.write("kısa olsun", with: nil, in: chat)
            try await wait(for: "the answer") { chats.before(in: chat).last?.answer == "Kısa anlattım." }
            #expect(model.questions == 2 && model.heard.contains("kısa olsun"), "\(model.questions): \(model.heard.suffix(300)), \(chats.book(of: chat).entries.map(\.kind))")
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    @Test("whoever stops it hears nothing of it any more, and the next request is done")
    func stopped() async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"answer "Geç kaldım.""#], after: .seconds(2))
        defer { model.end() }
        try await with(hands, model: model.address()) {
            assistant.ask("Bu sayfada ne yazıyor")
            try await wait(for: "the question") { model.questions == 1 }
            assistant.stop()
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
            #expect(assistant.phase == .idle && assistant.chats.last?.answer == "Durdurdun.")
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status)")
        }
    }

    @Test("the book opens before the first request, and the same one that comes again after the app was ended is answered out of it")
    func book() async throws {
        let folder = URL.temporaryDirectory.appending(path: "book-\(UUID().uuidString)"), key = Data(repeating: 7, count: 32)
        // the folder is of this test alone
        defer { try? FileManager.default.removeItem(at: folder) }
        let hands = Hands(), model = try RehearsedModel(says: [#"alarm "06:41""#], after: .zero)
        defer { model.end() }
        let address = await model.address(), alarm = Errand(text: "Sabah yediye alarm kur", isCalled: true, byPhrase: false)
        var notes: [String] = [], orders = 0, ends: [FromMac.Kind] = []
        // each of them is the app opened anew
        for place in [{ throw BookPlace.Trouble.keyRefused(errSecInteractionNotAllowed) }, { BookPlace(folder: folder, key: key) }, { BookPlace(folder: folder, key: key) }] as [() throws -> BookPlace] {
            let here = Here()
            (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = ({ true }, { true }, { hands.work($0) }, { #"[{"bundle_id":"com.apple.mobilenotes","name":"Notes","schemes":[]}]"# }, address)
            (here.place, here.onNote) = (place, { notes.append($0) })
            here.onMessage = { message in
                if message.type == .order, let id = message.id {
                    orders += 1
                    here.hear(.did(id, .init(isDone: true, text: "Kuruldu.")))
                }
                if [.done, .answer, .failed].contains(message.type) { ends.append(message.type) }
            }
            let beginning = await here.begin(alarm, mode: .smart)
            #expect(beginning == .begun)
            try await wait(for: "its end") { here.request == nil }
        }
        // without a book no alarm is set at all, and with one only once
        #expect(orders == 1 && ends == [.failed, .done, .done], "\(orders), \(ends)")
        #expect(notes.count == 1 && notes[0].contains("no place"), "\(notes)")
        #expect(FileManager.default.fileExists(atPath: folder.appending(path: "jobs.sealed").path))
    }

    @Test("what he asks for later is planned on this phone, and one that is not due does nothing")
    func plans() async throws {
        let folder = URL.temporaryDirectory.appending(path: "plans-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let hands = Hands(), model = try RehearsedModel(says: ["schedule \"daily 08:00\" \"Hava durumunu söyle\"\ndone \"Planladım.\""], after: .zero)
        defer { model.end() }
        let address = await model.address(), here = Here()
        var ends: [FromMac] = []
        (here.isAlone, here.isReady, here.work, here.apps, here.rehearsedModel) = ({ true }, { true }, { hands.work($0) }, { #"[{"bundle_id":"com.apple.mobilenotes","name":"Notes","schemes":[]}]"# }, address)
        here.place = { BookPlace(folder: folder, key: Data(repeating: 7, count: 32)) }
        here.onMessage = { message in
            // nobody judges here, so he is asked
            if message.type == .ask, let inquiry = message.inquiry { here.hear(.consent(true, to: inquiry.id, of: nil, words: nil)) }
            if [.done, .answer, .failed].contains(message.type) { ends.append(message) }
        }
        #expect(await here.begin(Errand(text: "Her sabah sekizde hava durumunu söyle", isCalled: true, byPhrase: false), mode: .smart) == .begun)
        try await wait(for: "its end") { here.request == nil }
        let plan = try #require(here.plans()?.plans.first)
        #expect(plan.task == "Hava durumunu söyle" && plan.when == "Her gün 08:00" && ends.last?.text == "Planladım.")
        #expect(PlanAlert.all(for: [plan]).alerts.map(\.repeats) == [true])
        // as if an old page stood there
        let late = Errand(text: plan.task, plan: .init(plan: plan.id, at: "2026-01-05T08:00:00"))
        #expect(await here.begin(late, mode: .smart) == .begun)
        try await wait(for: "its end") { here.request == nil }
        #expect(ends.last?.type == .failed && ends.last?.text?.contains("zamanı geçmiş") == true)
        #expect(here.unplan(plan.id) && here.plans()?.plans == [])
    }

    @Test("what he answers in his own words agrees to nothing, and whoever asked goes on with it", arguments: [false, true])
    func inHisWords(isSpoken: Bool) async throws {
        let hands = Hands(), model = try RehearsedModel(says: [#"schedule "daily 08:00" "Hava durumunu söyle""#, #"answer "Peki, planlamadım.""#], after: .zero)
        let folder = URL.temporaryDirectory.appending(path: "words-\(UUID().uuidString)"), here = assistant.here, place = here.place
        defer { here.place = place; model.end() }
        // without a book nothing is planned, and nobody is asked
        here.place = { BookPlace(folder: folder, key: Data(repeating: 7, count: 32)) }
        let chat = UUID(), chats = assistant.chats
        let say = { (words: String) in if isSpoken { assistant.rehearseSaid(words) } else { assistant.write(words, with: nil, in: chat) } }
        try await with(hands, model: model.address()) {
            assistant.ask("Her sabah sekizde hava durumunu söyle", with: nil, in: chat)
            try await wait(for: "his turn") { assistant.phase == .asking }
            say("Evet")
            try await wait(for: "the card again") { assistant.phase == .asking }
            #expect(chats.book(of: chat).needsKey && chats.book(of: chat).question != nil && model.questions == 1, "a yes takes the key, and nobody has to think about that")
            say("Yalnız bugün söyle")
            try await wait(for: "an answer") { chats.before(in: chat).last?.answer == "Peki, planlamadım." }
            #expect(model.questions == 2 && model.heard.contains("Yalnız bugün söyle") && !chats.book(of: chat).needsKey, "\(model.questions): \(model.heard.suffix(300))")
            #expect(chats.before(in: chat).last?.words == "Her sabah sekizde hava durumunu söyle\nYalnız bugün söyle" && chats.all.count { $0.id == chat } == 1)
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
        }
    }

    private static let signIn = "Sitede bankamla giriş yap, sonra oranımı söyle"

    /// With a book of its own and a model that calls him first.
    private func calling(_ says: [String], after time: Duration = .zero, _ work: (RehearsedModel) async throws -> Void) async throws {
        let folder = URL.temporaryDirectory.appending(path: "rests-\(UUID().uuidString)"), here = assistant.here, place = here.place
        let hands = Hands(), model = try RehearsedModel(says: [#"need login "İsteği bankanın uygulamasında onayla""#] + says, after: time)
        defer { here.place = place; model.end() }
        here.place = { BookPlace(folder: folder, key: Data(repeating: 7, count: 32)) }
        try await with(hands, model: model.address()) {
            assistant.rehearseAlone(Alone(isOn: true, hasMacHeard: true))
            defer { assistant.rehearseAlone(.no) }
            try await work(model)
        }
    }

    /// The same once his turn has come, in a chat of its own.
    private func called(_ says: [String], after time: Duration = .zero, _ work: (RehearsedModel, ChatSummary.ID) async throws -> Void) async throws {
        try await calling(says, after: time) { model in
            let chat = UUID()
            assistant.ask(Self.signIn, with: nil, in: chat)
            try await wait(for: "his turn") { assistant.phase == .asking && assistant.here.request == nil }
            #expect(assistant.inquiry?.content.contains("bankanın uygulamasında onayla") == true && assistant.job != nil, "\(String(describing: assistant.inquiry))")
            try await work(model, chat)
        }
    }

    @Test("a job rests while he signs in, and goes on when he says that he has")
    func rests() async throws {
        try await called([#"done "Oranın %18,5.""#]) { model, _ in
            // the bank may take minutes, and nobody is asked meanwhile
            try await Task.sleep(for: .seconds(1))
            #expect(model.questions == 1 && assistant.phase == .asking)
            // the bank may need so much memory that iOS ends the app
            let card = assistant.inquiry
            assistant.rehearseReturn()
            #expect(assistant.phase == .asking && assistant.inquiry == card && card != nil, "\(String(describing: assistant.inquiry))")
            // another request may have asked the same in the same words, and its key may still be on the lock screen
            assistant.answer(true, to: try #require(card?.id), of: "another")
            #expect(assistant.phase == .asking && model.questions == 1)
            assistant.answer(true, to: try #require(card?.id), of: try #require(assistant.job?.id))
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Oranın %18,5." && assistant.job == nil, "\(assistant.phase) \(assistant.status)")
        }
        try await called([#"done "Oranın %18,5.""#]) { _, _ in
            // behind another app
            assistant.rehearseSaid("Bitti")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Oranın %18,5." && assistant.job == nil, "\(assistant.phase) \(assistant.status)")
        }
    }

    @Test("what waits in the line is done while a job waits for him, and he is asked again after it")
    func besidesTheJob() async throws {
        let chats = assistant.chats, first = UUID(), second = UUID()
        try await calling([#"answer "Bu sayfa boş.""#], after: .seconds(1)) { model in
            assistant.ask(Self.signIn, with: nil, in: first)
            try await wait(for: "the question") { model.questions == 1 }
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: second)
            try await wait(for: "the answer") { chats.before(in: second).last?.answer == "Bu sayfa boş." }
            #expect(chats.book(of: first).question != nil && chats.request(in: first) != nil && model.questions == 2)
            try await wait(for: "his turn again") { assistant.phase == .asking }
            #expect(assistant.job?.need == assistant.inquiry && assistant.inquiry != nil)
            assistant.stop()
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
        }
    }

    @Test("the key on a card answers that card, also while something else is before him")
    func itsOwnCard() async throws {
        let chats = assistant.chats, other = UUID()
        try await called([#"answer "Bu sayfa boş.""#, #"done "Oranın %18,5.""#], after: .seconds(1)) { model, resting in
            assistant.ask("Bu sayfada ne yazıyor", with: nil, in: other)
            try await wait(for: "the other one") { model.questions == 2 }
            assistant.answer(true, in: resting)
            #expect(chats.book(of: resting).question == nil && assistant.heard == "Bu sayfada ne yazıyor", "\(assistant.heard)")
            try await wait(for: "the end of the job") { chats.before(in: resting).last?.answer == "Oranın %18,5." }
            #expect(chats.before(in: other).map(\.answer) == ["Bu sayfa boş."] && model.questions == 3 && assistant.job == nil)
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
        }
    }

    @Test("what the phone asks by itself is over when he turns to another card, and nothing comes of it")
    func anotherCard() async throws {
        let chats = assistant.chats, other = UUID(), arrivals = assistant.hands.arrivals
        // they are read from the disk only once
        #expect(arrivals.known != nil)
        let kept = arrivals.kept
        defer { arrivals.kept = kept }
        arrivals.kept.spots["home"] = Spot(latitude: 11.25, longitude: 10)
        try await called([#"done "Oranın %18,5.""#]) { model, resting in
            assistant.ask("Evimin yerini unut", with: nil, in: other)
            try await wait(for: "its question") { chats.book(of: other).question != nil }
            assistant.answer(true, in: resting)
            try await wait(for: "the end of the job") { chats.before(in: resting).last?.answer == "Oranın %18,5." }
            #expect(arrivals.kept.spots["home"] != nil && chats.before(in: other).map(\.answer) == ["Durdurdun."] && model.questions == 2)
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
        }
    }

    @Test("\"devam et\" in another chat goes on with the job there, and a stop ends it")
    func goesOnElsewhere() async throws {
        let chats = assistant.chats, other = UUID()
        try await called([#"done "Oranın %18,5.""#], after: .seconds(1)) { model, resting in
            let job = try #require(assistant.job?.id)
            assistant.ask("devam et", with: nil, in: other)
            try await wait(for: "the job there") { chats.request(in: other) == job && model.questions == 2 }
            #expect(chats.request(in: resting) == nil && chats.book(of: resting).question == nil)
            assistant.stop(in: other)
            try await wait(for: "the end of the agent") { assistant.here.request == nil && !assistant.phase.isBusy }
            #expect(chats.before(in: other) == [Here.Before(words: "devam et", answer: "Durdurdun.")] && model.questions == 2)
        }
    }

    @Test("a job that rests is over when he stops or deletes its chat, also while something else is before him")
    func endedElsewhere() async throws {
        let chats = assistant.chats
        for isDeleted in [false, true] {
            try await called([#"answer "Bu sayfa boş.""#], after: .seconds(1)) { model, resting in
                let other = UUID()
                assistant.ask("Bu sayfada ne yazıyor", with: nil, in: other)
                try await wait(for: "the other one") { model.questions == 2 }
                if isDeleted { assistant.remove(resting) } else { assistant.stop(in: resting) }
                try await wait(for: "the answer") { chats.before(in: other).last?.answer == "Bu sayfa boş." }
                try await wait(for: "the end of the job") { assistant.job == nil && assistant.here.request == nil && !assistant.phase.isBusy }
                #expect(assistant.here.waiting() == nil && chats.request(in: resting) == nil && model.questions == 2)
                #expect(chats.all.contains { $0.id == resting } != isDeleted && chats.all.count { $0.title.hasPrefix("Sitede bankamla") && $0.hasWorked == nil } == 0)
            }
        }
    }

    @Test("a job that rests ends when he does not want it any more")
    func givenUp() async throws {
        for giveUp in [{ $0.answer(false) }, { $0.stop() }] as [(Assistant) -> Void] {
            try await called([#"done "Oranın %18,5.""#]) { model, _ in
                giveUp(assistant)
                try await wait(for: "an end") { !assistant.phase.isBusy }
                #expect(assistant.phase == .failed && assistant.job == nil && model.questions == 1, "\(assistant.phase) \(assistant.status)")
            }
        }
    }

    private static let lock = Errand(text: "Telefonu kilitle", isCalled: true, byPhrase: false)

    @Test("while the list of apps is on its way the request is taken: a Mac that is paired meanwhile gets it whole, and a stop takes it back")
    func beforeItBegins() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            let here = assistant.here, apps = here.apps
            for (change, expected) in [({ here.isAlone = { false } }, Here.Beginning.notAlone), ({ here.hear(.stop(Self.lock.id.uuidString)) }, .takenBack)] {
                here.isAlone = { true }
                here.apps = {
                    #expect(here.request == Self.lock.id.uuidString)
                    let second = await here.begin(Errand(text: "Feneri aç", isCalled: true, byPhrase: false), mode: .smart)
                    #expect(second == .busy)
                    change()
                    return await apps()
                }
                let beginning = await here.begin(Self.lock, mode: .smart)
                #expect(beginning == expected && here.request == nil && hands.asked.isEmpty)
            }
        }
    }

    @Test("stopped and said again at once, it is done once, after the press that was on its way")
    func stoppedAndSaidAgain() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            var isPressing = false
            assistant.here.work = { op in
                guard op.hasPrefix(#"{"op":"perform""#) else { return hands.work(op) }
                #expect(!isPressing, "two hands at once")
                isPressing = true
                try? await Task.sleep(for: .milliseconds(2_500))
                isPressing = false
                return hands.work(op)
            }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "a press on its way") { isPressing }
            assistant.stop()
            assistant.ask("Telefonu kilitle")
            try await wait(for: "a word about why it takes so long") { assistant.status == "Öncekini bitiriyorum" }
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed, "\(assistant.status), asked: \(hands.asked)")
            try await wait(for: "the end of the agent") { assistant.here.request == nil }
            #expect(!isPressing)
        }
    }

    @Test("hands whose answer nobody can read end the request, and it does not wait for ever")
    func unreadable() async throws {
        let hands = Hands()
        try await with(hands, model: nil) {
            assistant.here.work = { _ in "" }
            assistant.ask("Telefonu kilitle")
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .failed)
        }
    }

    /// Everything in it is made up.
    @Test("what a Mac has learned is taken over and let go of, and the Mac hears both")
    func learned() async throws {
        let here = assistant.here, real = here.place
        let folder = URL.temporaryDirectory.appending(path: "learned-\(UUID().uuidString)")
        defer { here.place = real }
        here.place = { BookPlace(folder: folder, key: Data(repeating: 7, count: 32)) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let package = Data(#"{"origin":"a","today":"2026-12-29","habits":[{"pattern":"radyo aç","lines":["open \"Radyo\""],"failed":0,"last":"2026-12-01T09:00:00"}],"facts":{"facts":[],"gone":[],"last_id":0},"ways":[],"maps":{"maps":[]}}"#.utf8)
        let id = SHA256.hash(data: package).map { String(format: "%02x", $0) }.joined()
        let piece = #"{"type":"along","id":"\#(id)","part":0,"of":1,"text":"\#(package.base64EncodedString())"}"#
        let letGo = #"{"type":"let_go"}"#
        #expect(Link.isLearned(Data(piece.utf8)) && Link.isLearned(Data(letGo.utf8)) && !Link.isLearned(Data(#"{"type":"leaving"}"#.utf8)))
        // in the order in which they came, however long the first one takes
        async let taken = here.learned(piece)
        async let gone = here.learned(letGo)
        let answers = try await (#require(taken), #require(gone))
        #expect(answers.0.contains(#""went":"kept""#) && answers.0.contains(#""type":"took""#) && answers.0.contains(id), "\(answers.0)")
        #expect(answers.1.contains(#""type":"has_let_go""#) && answers.1.contains(#""is_done":true"#), "\(answers.1)")
        #expect(await here.learned(#"{"type":"leaving"}"#) == nil)
    }

    @Test("he reads that nothing came along until it has")
    func leftBehind() throws {
        defer { assistant.rehearseAlone(.no) }
        assistant.rehearseAlone(Alone(isOn: true, hasMacHeard: false))
        func says(_ line: String) throws { assistant.link.onMessage(try JSONDecoder().decode(FromMac.self, from: Data(line.utf8))) }
        try says(#"{"type":"leaving","is_left_behind":true}"#)
        // in a simulator without a Keychain nobody knows whether there is a Mac to call back, and that is what the page tells first
        #expect(assistant.alone.missing?.contains("kapatıp yeniden aç") == true && assistant.alone.hasMacHeard)
        try says(#"{"type":"leaving"}"#)
        #expect(assistant.alone.missing == nil && assistant.alone.hasMacHeard)
        // saved by a version from before
        #expect(try JSONDecoder().decode(Alone.self, from: Data(#"{"isOn":true,"hasMacHeard":true}"#.utf8)).isLeftBehind == nil)
    }
}
