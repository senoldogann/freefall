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
        try #require(isTrue(), what)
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
            assistant.ask("Saat kaç", with: attachment)
            try await wait(for: "the look at it") { assistant.status == "Eki inceliyorum" || !assistant.phase.isBusy }
            try await wait(for: "an answer") { !assistant.phase.isBusy && assistant.here.request == nil }
            #expect(assistant.status == "Deneme yanıtı." && model.questions == 2 && !hands.asked.isEmpty)
            #expect(assistant.past.first?.request == "Saat kaç" && assistant.past.first?.answer == "Deneme yanıtı.")
            assistant.here.isReady = { false }
            assistant.ask("Bunu not al", with: attachment)
            try await wait(for: "a refusal") { !assistant.phase.isBusy }
            assistant.here.isReady = { true }
            assistant.here.isAlone = { false }
            assistant.ask("Bunu not al", with: attachment)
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
            #expect(assistant.past.first?.request == "Telefonu kilitle")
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
            #expect(assistant.here.justNow().last == Here.Before(words: "Bu sayfada ne yazıyor", answer: "Bu sayfa boş."))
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

    @Test("half an hour later he may still speak of the last six requests, also of one that came to nothing")
    func lately() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let turn = { (request: String, minutes: Double, hasWorked: Bool, answer: String?) in
            Turn(id: UUID(), request: request, result: "Yapıldı.", hasWorked: hasWorked, date: now.addingTimeInterval(-60 * minutes), answer: answer)
        }
        let turns = [turn("d", 2, false, "Bulamadım."), turn("c", 20, true, nil), turn("b", 29, true, "Üç kişi."), turn("a", 31, true, nil)]
        #expect(Turn.lately(turns, at: now).map(\.words) == ["b", "c", "d"])
        #expect(Turn.lately((1...8).map { turn("\($0)", Double($0), true, nil) }, at: now).map(\.words) == ["6", "5", "4", "3", "2", "1"])
        #expect(Turn.lately(turns, at: now).last?.answer == "Bulamadım.")
        #expect(Turn.lately(turns, at: now.addingTimeInterval(120)).map(\.words) == ["c", "d"])
        #expect(Turn.lately(turns, at: now.addingTimeInterval(1800)).isEmpty)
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
            #expect(assistant.phase == .idle && assistant.past.first?.answer != "Geç kaldım.")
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
            if message.type == .ask, let inquiry = message.inquiry { here.hear(.consent(true, to: inquiry.id)) }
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

    /// Until his turn comes, with a book of its own and a model that calls him first.
    private func called(_ says: [String], _ work: (RehearsedModel) async throws -> Void) async throws {
        let folder = URL.temporaryDirectory.appending(path: "rests-\(UUID().uuidString)"), here = assistant.here, place = here.place
        let hands = Hands(), model = try RehearsedModel(says: [#"need login "İsteği bankanın uygulamasında onayla""#] + says, after: .zero)
        defer { here.place = place; model.end() }
        here.place = { BookPlace(folder: folder, key: Data(repeating: 7, count: 32)) }
        try await with(hands, model: model.address()) {
            assistant.rehearseAlone(Alone(isOn: true, hasMacHeard: true))
            defer { assistant.rehearseAlone(.no) }
            assistant.ask("Sitede bankamla giriş yap, sonra oranımı söyle")
            try await wait(for: "his turn") { assistant.phase == .asking && here.request == nil }
            #expect(assistant.inquiry?.content.contains("bankanın uygulamasında onayla") == true && assistant.job != nil, "\(String(describing: assistant.inquiry))")
            try await work(model)
        }
    }

    @Test("a job rests while he signs in, and goes on when he says that he has")
    func rests() async throws {
        try await called([#"done "Oranın %18,5.""#]) { model in
            // the bank may take minutes, and nobody is asked meanwhile
            try await Task.sleep(for: .seconds(1))
            #expect(model.questions == 1 && assistant.phase == .asking)
            // the bank may need so much memory that iOS ends the app
            let card = assistant.inquiry
            assistant.rehearseReturn()
            #expect(assistant.phase == .asking && assistant.inquiry == card && card != nil, "\(String(describing: assistant.inquiry))")
            assistant.answer(true)
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Oranın %18,5." && assistant.job == nil, "\(assistant.phase) \(assistant.status)")
        }
        try await called([#"done "Oranın %18,5.""#]) { _ in
            // spoken, because a question is open
            assistant.turnToOwner()
            assistant.follow(AsyncThrowingStream { words in
                words.yield("Bitti")
                words.finish()
            }, for: .seconds(1))
            try await wait(for: "an end") { !assistant.phase.isBusy }
            #expect(assistant.phase == .landed && assistant.status == "Oranın %18,5." && assistant.job == nil, "\(assistant.phase) \(assistant.status)")
        }
    }

    @Test("a job that rests ends when he does not want it any more")
    func givenUp() async throws {
        for giveUp in [{ $0.answer(false) }, { $0.stop() }] as [(Assistant) -> Void] {
            try await called([#"done "Oranın %18,5.""#]) { model in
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
