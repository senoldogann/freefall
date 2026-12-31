import Foundation
import Testing

@testable import Freefall

/// A simulator has neither a Mac nor, on a server, any sound. What can be done without them has to work there.
@MainActor
@Suite("Without a Mac and without sound", .serialized)
struct WithoutMacTests {
    private let assistant = Assistant.shared

    /// Until something has become true. Whoever asked for it says what is missing.
    private func wait(for what: Comment, _ isTrue: () -> Bool) async throws {
        for _ in 0..<100 where !isTrue() { try await Task.sleep(for: .milliseconds(50)) }
        try #require(isTrue(), what)
    }

    private func onReconnect() -> [ToMac] {
        var sent: [ToMac] = []
        assistant.resumeListening { sent.append($0) }
        return sent
    }

    private func startSpeaking() -> AsyncThrowingStream<String, any Error>.Continuation {
        assistant.turnToOwner()
        let (words, speech) = AsyncThrowingStream<String, any Error>.makeStream()
        assistant.follow(words, for: .seconds(8))
        return speech
    }

    private func expectOnlyListening() throws {
        let sent = onReconnect()
        try #require(sent.count == 1)
        if case .listening = sent[0] { return }
        Issue.record("Expected only listening")
    }

    @Test("a correction to silence or a local order replaces even a partial the Mac could have heard", arguments: ["", "  \t\n", "saat kaç"])
    func correctedBeforeReconnect(to correction: String) async throws {
        defer { assistant.stop() }
        let speech = startSpeaking()
        defer { speech.finish() }
        speech.yield("Deneme")
        try await wait(for: "the first words") { assistant.heard == "Deneme" }
        speech.yield(correction)
        try await wait(for: "the correction") { assistant.heard == correction }
        try expectOnlyListening()
    }

    @Test("stopping discards the partial even if another request begins at once")
    func reconnectAfterStop() async throws {
        defer { assistant.stop() }
        assistant.stop()
        #expect(onReconnect().isEmpty)
        let speech = startSpeaking()
        defer { speech.finish() }
        speech.yield("Deneme")
        try await wait(for: "the first words") { assistant.heard == "Deneme" }
        // The recognizer has queued one last correction before the stop button is pressed.
        speech.yield("Deneme sayfasında")
        assistant.stop()
        #expect(onReconnect().isEmpty)
        assistant.turnToOwner()
        await Task.yield()
        #expect(assistant.heard.isEmpty)
        try expectOnlyListening()
    }

    @Test("after handover the Mac gets no partial even though the words are still on screen")
    func reconnectAfterHandover() async throws {
        let alone = assistant.here.isAlone
        assistant.here.isAlone = { false }
        defer {
            assistant.stop()
            assistant.here.isAlone = alone
        }
        let speech = startSpeaking()
        speech.yield("Deneme sayfasında ne yazıyor?")
        speech.finish()
        try await wait(for: "handover") { assistant.phase == .working }
        #expect(!assistant.heard.isEmpty && onReconnect().isEmpty)
    }

    @Test("a Mac that arrives mid-sentence hears only the latest words, immediately after listening")
    func reconnectWhileSpeaking() async throws {
        defer { assistant.stop() }
        let speech = startSpeaking()
        assistant.wasCalledByPhrase()
        defer { speech.finish() }
        let latest = "Deneme sayfasında  ne yazıyor?"
        speech.yield("Deneme")
        speech.yield("Deneme sayfasında")
        speech.yield(latest)
        try await wait(for: "the latest words") { assistant.heard == latest }
        let sent = onReconnect()
        try #require(sent.count == 2)
        guard case .listening = sent[0], case let .hearing(text, byPhrase, isCalled) = sent[1] else {
            Issue.record("Expected listening followed by hearing")
            return
        }
        #expect(text == latest && byPhrase && isCalled)
    }

    @Test("a request that was typed is answered, and the app is still there after the audio would have ended it")
    func typed() async throws {
        assistant.ask("saat kaç")
        try await wait(for: "an answer") { assistant.phase == .landed }
        #expect(assistant.status.hasPrefix("Saat"), "\(assistant.status)")
        #expect(assistant.past.first?.request == "saat kaç")
        // Apple's library waits ten seconds for the audio before it ends the app
        try await Task.sleep(for: .seconds(12))
    }

    @Test("what Siri is told is answered to Siri, and nothing is started while something else runs")
    func toldBySiri() async throws {
        defer { assistant.stop() }
        assistant.stop()
        let reply = await assistant.askForSiri("saat kaç")
        #expect(reply.words.hasPrefix("Saat"), "\(reply)")
        #expect(assistant.phase == .landed && assistant.past.first?.request == "saat kaç")
        assistant.turnToOwner()
        let second = await assistant.askForSiri("saat kaç")
        #expect(second == .busy)
        #expect(assistant.phase == .listening)
    }

    @Test("half a sentence is not carried out when the recognizer fails in the middle of it")
    func brokenOff() async throws {
        struct Broken: Error {}
        let before = assistant.past.count
        defer { assistant.stop() }
        assistant.turnToOwner()
        // understood by itself, so it would be answered at once
        assistant.follow(AsyncThrowingStream { words in
            words.yield("saat kaç")
            words.finish(throwing: Broken())
        }, for: .seconds(8))
        try await wait(for: "an end") { assistant.phase != .listening }
        #expect(assistant.phase == .failed && assistant.status == "Sözlerini alamadım, yarıda kaldı. Bir daha söyler misin?")
        #expect(assistant.past.count == before)
    }

    @Test("whoever wants to speak reads why that does not work here")
    func spoken() async throws {
        do {
            try await assistant.listen()
            Issue.record("it listens to nobody")
        } catch let failure as Ear.Failure {
            guard case .noMicrophone = failure else { throw failure }
        }
        #expect(assistant.phase == .idle)
    }

    @Test("whoever calls from another app reads why nobody listens, and it does not vanish at once")
    func called() async throws {
        await #expect(throws: Ear.Failure.self) { try await TalkIntent().perform() }
        #expect(assistant.phase == .failed && assistant.status == Assistant.reason(for: Ear.Failure.noMicrophone))
        assistant.stop()
    }

    @Test("a microphone that a call has is told from one that iOS only keeps shut behind other apps, for which it helps to come to the front")
    func busy() {
        let isBusy = { (code: Int) in
            if case .busy = Ear.Failure(opening: NSError(domain: NSOSStatusErrorDomain, code: code)) { true } else { false }
        }
        // the second is "cannot interrupt others"
        #expect(isBusy(561_017_449) && !isBusy(560_557_684))
    }

    @Test("a question of the Mac goes with the line on which it was asked, and comes back when it is asked again")
    func question() throws {
        let news = Data(#"{"type":"job","job":{"id":"1","request":"Deneme","steps":[],"need":{"question":"Göndereyim mi?","place":"Deneme","content":"Örnek","yes":"Gönder"}}}"#.utf8)
        let asked = try JSONDecoder().decode(FromMac.self, from: news)
        defer { assistant.stop() }
        assistant.link.onMessage(asked)
        #expect(assistant.phase == .asking && assistant.inquiry != nil)
        assistant.link.onChange(false)
        #expect(assistant.phase == .working && assistant.inquiry == nil && assistant.job?.id == "1" && assistant.job?.need == nil)
        // a finger that was on its way presses nothing
        assistant.answer(true)
        #expect(assistant.phase == .working && assistant.status == "Mac'ine bağlanıyorum")
        assistant.link.onMessage(asked)
        #expect(assistant.phase == .asking && assistant.inquiry == asked.job?.need)
    }

    @Test("a question for whose answer nobody waits any more is gone, and a yes that comes too late is taken back")
    func expired() throws {
        func tell(_ line: String) throws { assistant.link.onMessage(try JSONDecoder().decode(FromMac.self, from: Data(line.utf8))) }
        let question = #"{"type":"ask","question":"Göndereyim mi?","place":"Ali, WhatsApp","content":"Geliyorum","yes":"Gönder"}"#
        let expired = #"{"type":"expired","about":"Göndereyim mi?\nAli, WhatsApp\nGeliyorum"}"#
        defer { assistant.stop() }
        try tell(#"{"type":"job","job":{"id":"2","request":"Deneme","steps":[]}}"#)
        try tell(question)
        #expect(assistant.phase == .asking && assistant.inquiry != nil)
        try tell(#"{"type":"expired","about":"Sileyim mi?\nNotlar\nSil"}"#)
        #expect(assistant.phase == .asking, "that was another question")
        try tell(expired)
        #expect(assistant.phase == .working && assistant.inquiry == nil && assistant.status == Assistant.unanswered)
        // the finger was slower than the end of the question
        assistant.answer(true)
        #expect(assistant.phase == .working && assistant.status == Assistant.unanswered)
        // and here the yes was on its way when the time was over
        try tell(question)
        assistant.answer(true)
        #expect(assistant.status == "Tamam, yapıyorum")
        try tell(expired)
        #expect(assistant.phase == .working && assistant.status == Assistant.unanswered)
        // whoever said no has heard already that it is not done
        try tell(question)
        assistant.answer(false)
        try tell(expired)
        #expect(assistant.status == "Peki, yapmıyorum")
    }

    @Test("an app that runs behind others and has no page is told whether it may make a sound")
    func soundWithoutPage() throws {
        let (isSilent, page) = (Loudspeaker.isSilent, assistant.onRehearsal)
        defer { (Loudspeaker.isSilent, assistant.onRehearsal) = (isSilent, page) }
        assistant.onRehearsal = { _ in }
        for (words, isMute) in [("silent", true), ("aloud", false)] {
            let line = #"{"type":"rehearse","link":"freefall://rehearse?key=00&words=\#(words)"}"#
            assistant.link.onMessage(try JSONDecoder().decode(FromMac.self, from: Data(line.utf8)))
            #expect(Loudspeaker.isSilent == isMute)
        }
    }

    @Test("a silence for tests that nobody has ended is over after a while")
    func silenceEnds() throws {
        let isSilent = Loudspeaker.isSilent
        defer { Loudspeaker.isSilent = isSilent }
        Loudspeaker.isSilent = true
        let end = try #require(UserDefaults.standard.object(forKey: Loudspeaker.silentUntil) as? Date)
        #expect((60...3600).contains(end.timeIntervalSinceNow))
        UserDefaults.standard.set(Date.now.addingTimeInterval(-1), forKey: Loudspeaker.silentUntil)
        #expect(!Loudspeaker.isSilent)
    }

    @Test("what a job has read is told, and not written down")
    func jobResult() throws {
        let job = #"{"type":"job","job":{"id":"3","request":"Örnek iş","steps":[]}}"#
        let done = #"{"type":"done","task":"3","text":"Örnek bir sayfadan okunan"}"#
        defer { assistant.stop() }
        for news in [job, done] { assistant.link.onMessage(try JSONDecoder().decode(FromMac.self, from: Data(news.utf8))) }
        #expect(assistant.status == "Örnek bir sayfadan okunan")
        #expect(assistant.past.first?.request == "Örnek iş" && assistant.past.first?.result == "Yapıldı.")
        #expect(assistant.past.first?.answer == "Örnek bir sayfadan okunan")
    }

    @Test("what the Mac told last can be read without it")
    func lastSeen() async throws {
        let file = KeptFile<[String]>("test-\(UUID().uuidString).json")
        #expect(content(of: file) == nil)
        try await file.write(["müzik", "Spotify"])
        #expect(content(of: file) == ["müzik", "Spotify"])
    }
    private func content(of file: KeptFile<[String]>) -> [String]? {
        if case let .content(found) = file.read() { found } else { nil }
    }
}

@Suite("What he hears when the Mac is not there for a request")
struct GoneTests {
    @Test("that a request goes on later is said once for it, however often the line goes")
    func promise() {
        #expect(Gone.isNews("a", after: nil))
        #expect(!Gone.isNews("a", after: "a"))
        #expect(Gone.isNews("b", after: "a"))
        #expect(Gone.isNews(nil, after: nil))
    }

    @Test("a request waits for eight seconds and one that the Mac has for two minutes, however long the app has slept meanwhile", arguments: [(0, false), (7, false), (8, true), (3600, true)])
    func waits(seconds: Int, isOver: Bool) {
        let lost = ContinuousClock.now
        #expect(Gone.isTooLate(since: lost, at: lost.advanced(by: .seconds(seconds)), wasSent: false) == isOver)
        #expect(Gone.isTooLate(since: lost, at: lost.advanced(by: .seconds(seconds)), wasSent: true) == (seconds >= 120))
        #expect(!Gone.isTooLate(since: nil, at: lost, wasSent: true))
    }

    @Test("what the Mac has is gone on with, and only what was never sent is surely not done")
    func texts() {
        for (wasSent, hasMac) in [(true, true), (false, true), (true, false)] {
            #expect(Gone.text(isJob: true, wasSent: wasSent, wasTaken: false, hasMac: hasMac).contains("sürdüreceğim"))
        }
        #expect(Gone.text(isJob: false, wasSent: true, wasTaken: true, hasMac: true).contains("sürdüreceğim"))
        #expect(Gone.text(isJob: false, wasSent: true, wasTaken: false, hasMac: true).contains("bilmiyorum"))
        #expect(Gone.text(isJob: false, wasSent: false, wasTaken: false, hasMac: true).contains("göndermedim"))
        #expect(Gone.text(isJob: false, wasSent: false, wasTaken: false, hasMac: false).contains("Mac'in gerekiyor"))
    }

    @Test("a tunnel that another VPN has replaced is told from one that he switched off")
    @MainActor func standing() {
        #expect(OwnWay.Standing(isOn: true, isEnabled: true, isOnDemand: true) == .on)
        #expect(OwnWay.Standing(isOn: false, isEnabled: false, isOnDemand: false) == .switchedOff)
        #expect(OwnWay.Standing(isOn: false, isEnabled: false, isOnDemand: true) == .replaced)
        #expect(OwnWay.Standing(isOn: false, isEnabled: true, isOnDemand: true) == .notStarted)
    }

    @Test("the weather says what was missing on the phone")
    @MainActor func weather() {
        #expect(Gone.weather(.notAllowed(.place)).contains("konumunu"))
        #expect(!Gone.weather(.noWeather).contains("Mac") && !Gone.weather(nil).contains("Mac"))
    }
}
