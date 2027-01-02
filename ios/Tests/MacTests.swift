import Foundation
import Testing

@testable import Freefall

/// What a Mac hears of several requests. It is played: what would be sent is written down, and what it says comes as from the line.
@MainActor
@Suite("Several requests and a Mac", .serialized)
struct MacTests {
    private let assistant = Assistant.shared

    @MainActor
    private final class PlayedMac {
        private(set) var heard: [ToMac] = []
        private let link = Assistant.shared.link

        func comes() {
            link.played = { [weak self] in self?.heard.append($0) }
            link.onChange(true)
        }

        func goes() {
            link.played = nil
            link.onChange(false)
        }

        func says(_ line: String) throws { link.onMessage(try JSONDecoder().decode(FromMac.self, from: Data(line.utf8))) }

        func answers(_ request: String?, _ text: String) throws { try says(#"{"type":"answer","task":"\#(try #require(request))","text":"\#(text)"}"#) }

        var errands: [Errand] { heard.compactMap { if case let .task(errand) = $0 { errand } else { nil } } }
        var tasks: [String] { errands.map(\.text) }
        /// What it is told of the jobs that the app has before it, each time it asks for that.
        var kept: [[String]] { heard.compactMap { if case let .keeps(jobs) = $0 { jobs } else { nil } } }
        func isStopped(_ request: String) -> Bool { heard.contains { if case .stop(request) = $0 { true } else { false } } }
    }

    private func with(_ work: (PlayedMac) async throws -> Void) async throws {
        let here = assistant.here, isAlone = here.isAlone, mac = PlayedMac()
        here.isAlone = { false }
        mac.comes()
        defer {
            // nothing is left for the next one
            for chat in assistant.chats.standing.keys { assistant.stop(in: chat) }
            mac.goes()
            here.isAlone = isAlone
        }
        try await work(mac)
    }

    private let names = ["Birinci", "İkinci", "Üçüncü", "Dördüncü"].map { "\($0) soru nedir" }

    @Test("a Mac that says nothing gets one after the other, and one that does three at once gets three")
    func atOnce() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            for (words, chat) in zip(names, places) { assistant.ask(words, with: nil, in: chat) }
            #expect(mac.tasks == [names[0]])
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(mac.tasks == Array(names.prefix(3)), "those that waited go at once")
            guard case .waitingForPhone? = chats.standing[places[3]] else { Issue.record("\(chats.standing)"); return }
            // the second one is through first, and its place is free
            try mac.answers(chats.request(in: places[1]), "İki.")
            #expect(mac.tasks == names && chats.before(in: places[1]).map(\.answer) == ["İki."])
            // each of them is stopped by itself
            let third = try #require(chats.request(in: places[2]))
            assistant.stop(in: places[2])
            #expect(mac.isStopped(third) && chats.request(in: places[0]) != nil && chats.request(in: places[3]) != nil)
            try mac.answers(chats.request(in: places[3]), "Dört.")
            try mac.answers(chats.request(in: places[0]), "Bir.")
            #expect(chats.before(in: places[0]).map(\.answer) == ["Bir."] && chats.before(in: places[3]).map(\.answer) == ["Dört."] && chats.standing.isEmpty)
        }
    }

    @Test("when the line breaks the Mac is asked for all of them again, and one that is over is not")
    func lineBreaks() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(3) { assistant.ask(words, with: nil, in: chat) }
            try mac.answers(chats.request(in: places[0]), "Bir.")
            mac.goes()
            let before = mac.tasks.count
            mac.comes()
            #expect(Set(mac.tasks.dropFirst(before)) == Set(names[1...2]))
        }
    }

    @Test("two jobs of a Mac stand beside each other, and each is asked about and ends in its own chat")
    func twoJobs() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        func tell(_ mac: PlayedMac, of job: String, _ words: String, need: String = "null") throws {
            try mac.says(#"{"type":"job","task":"\#(job)","job":{"id":"\#(job)","request":"\#(words)","steps":[],"need":\#(need)}}"#)
        }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(2) { assistant.ask(words, with: nil, in: chat) }
            let (one, two) = (try #require(chats.request(in: places[0])), try #require(chats.request(in: places[1])))
            try tell(mac, of: two, names[1])
            try tell(mac, of: one, names[0])
            assistant.ask(names[2], with: nil, in: places[2])
            #expect(mac.tasks.count == 3)
            // the first one needs him while he is at the third
            try tell(mac, of: one, names[0], need: #"{"question":"Göndereyim mi?","place":"Deneme","content":"Örnek","yes":"Gönder"}"#)
            #expect(chats.book(of: places[0]).question?.question == "Göndereyim mi?" && assistant.inquiry == nil && assistant.talkedIn == places[2])
            try mac.says(#"{"type":"done","task":"\#(two)","text":"İkinci bitti."}"#)
            #expect(chats.before(in: places[1]).map(\.answer) == ["İkinci bitti."] && chats.request(in: places[0]) == one)
            // the one that waits for him takes no place
            assistant.ask(names[3], with: nil, in: places[3])
            #expect(mac.tasks.count == 4)
            try mac.answers(chats.request(in: places[3]), "Dört.")
            try mac.answers(chats.request(in: places[2]), "Üç.")
            for _ in 0..<400 where assistant.phase != .asking { try await Task.sleep(for: .milliseconds(50)) }
            #expect(assistant.phase == .asking && assistant.talkedIn == places[0], "\(assistant.phase)")
            assistant.answer(true, in: places[0])
            #expect(mac.heard.contains { if case .consent(true, _, one, nil) = $0 { true } else { false } })
            try mac.says(#"{"type":"done","task":"\#(one)","text":"Birinci bitti."}"#)
            #expect(chats.before(in: places[0]).map(\.answer) == ["Birinci bitti."] && chats.standing.isEmpty)
        }
    }

    @Test("once the line is back a job that waits for him leaves its place to the next one")
    func placeOfAJob() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(3) { assistant.ask(words, with: nil, in: chat) }
            let one = try #require(chats.request(in: places[0]))
            let line = #"{"type":"job","task":"\#(one)","job":{"id":"\#(one)","request":"\#(names[0])","steps":[],"need":{"question":"Göndereyim mi?","place":"Deneme","content":"Örnek","yes":"Gönder"}}}"#
            try mac.says(line)
            mac.goes()
            mac.comes()
            try mac.says(#"{"type":"at_once","count":3}"#)
            // whether it still waits for him nobody has said yet
            assistant.ask(names[3], with: nil, in: places[3])
            #expect(!mac.tasks.contains(names[3]))
            try mac.says(line)
            #expect(mac.tasks.last == names[3] && chats.book(of: places[0]).question != nil)
        }
    }

    /// What the Mac says of a job.
    private func line(_ job: String, _ words: String, need: String? = nil) -> String {
        let need = need.map { #"{"question":"\#($0)","place":"Deneme","content":"Örnek","yes":"Gönder"}"# } ?? "null"
        return #"{"type":"job","task":"\#(job)","job":{"id":"\#(job)","request":"\#(words)","steps":[],"need":\#(need)}}"#
    }

    @Test("a job that has ended while nobody was on the line ends in the app as well, and its place is free")
    func lostEnd() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(mac.kept == [[]])
            for (words, chat) in zip(names, places).prefix(3) { assistant.ask(words, with: nil, in: chat) }
            let one = try #require(chats.request(in: places[0]))
            try mac.says(line(one, names[0], need: "Göndereyim mi?"))
            // behind what is before him
            assistant.answer(true, in: places[0])
            #expect(chats.book(of: places[0]).question == nil && chats.request(in: places[0]) == one)
            mac.goes()
            mac.comes()
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(mac.kept.last == [one])
            assistant.ask(names[3], with: nil, in: places[3])
            #expect(!mac.tasks.contains(names[3]), "as far as anybody knows it goes on")
            try mac.says(#"{"type":"done","task":"\#(one)","text":"Gönderdim."}"#)
            #expect(chats.before(in: places[0]).map(\.answer) == ["Gönderdim."] && mac.tasks.last == names[3])
        }
    }

    @Test("what has become a job is asked for by its number once the line is back, and is not begun anew", arguments: [true, false])
    func jobAfterABreak(isBeforeHim: Bool) async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            assistant.ask(names[0], with: nil, in: places[0])
            let one = try #require(chats.request(in: places[0]))
            try mac.says(line(one, names[0]))
            if !isBeforeHim { assistant.ask(names[1], with: nil, in: places[1]) }
            let before = mac.tasks.count
            mac.goes()
            mac.comes()
            #expect(!mac.tasks.dropFirst(before).contains(names[0]))
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(mac.kept.last == [one])
            // he had declined it, and the line broke before he read that
            try mac.says(#"{"type":"failed","task":"\#(one)","text":"Peki, bıraktım."}"#)
            #expect(chats.before(in: places[0]).map(\.answer) == ["Peki, bıraktım."] && !mac.tasks.dropFirst(before).contains(names[0]))
        }
    }

    @Test("whatever he has stopped without a Mac on the line it hears later")
    func stopsWithoutALine() async throws {
        let chats = assistant.chats, places = (0..<7).map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            let jobs = try places.enumerated().map { number, place in
                assistant.ask("\(number). iş nedir", with: nil, in: place)
                let job = try #require(chats.request(in: place))
                try mac.says(line(job, "\(number). iş nedir", need: "Hazır mı?"))
                return job
            }
            mac.goes()
            for place in places { assistant.stop(in: place) }
            mac.comes()
            #expect(jobs.allSatisfy(mac.isStopped))
        }
    }

    @Test("a job that goes on behind something else asks him in the middle of a part, and hears his answer")
    func asksInTheMiddle() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(2) { assistant.ask(words, with: nil, in: chat) }
            let one = try #require(chats.request(in: places[0]))
            try mac.says(line(one, names[0], need: "Hazır mı?"))
            assistant.answer(true, in: places[0])
            try mac.says(#"{"type":"ask","task":"\#(one)","question":"Siliyim mi?","place":"Deneme","content":"Not","yes":"Sil"}"#)
            let asked = try #require(chats.book(of: places[0]).question)
            #expect(asked.question == "Siliyim mi?" && assistant.talkedIn == places[1], "he is at the other one")
            #expect(assistant.hands.people.isWanted(one), "whom it means by a name is still looked for")
            let about = String(decoding: try JSONEncoder().encode(asked.id), as: UTF8.self)
            try mac.says(#"{"type":"expired","task":"\#(one)","about":\#(about)}"#)
            #expect(chats.book(of: places[0]).question == nil)
            try mac.says(#"{"type":"ask","task":"\#(one)","question":"Siliyim mi?","place":"Deneme","content":"Not","yes":"Sil"}"#)
            assistant.answer(false, in: places[0])
            #expect(mac.heard.contains { if case .consent(false, asked.id, one, nil) = $0 { true } else { false } } && chats.book(of: places[0]).question == nil)
        }
    }

    @Test("that a Mac has no job any more ends none that waits for him")
    func noJob() async throws {
        let chats = assistant.chats, place = UUID()
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            assistant.ask(names[0], with: nil, in: place)
            let one = try #require(chats.request(in: place))
            try mac.says(line(one, names[0], need: "Göndereyim mi?"))
            #expect(assistant.phase == .asking)
            try mac.says(#"{"type":"job"}"#)
            #expect(assistant.phase == .asking && chats.request(in: place) == one && !mac.isStopped(one))
        }
    }

    @Test("a Mac that does one after the other tells its jobs apart as well, and each ends in its own chat")
    func oneAfterTheOther() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":1}"#)
            for (words, chat) in zip(names, places).prefix(3) { assistant.ask(words, with: nil, in: chat) }
            #expect(mac.tasks == [names[0]])
            let one = try #require(chats.request(in: places[0]))
            try mac.says(line(one, names[0], need: "Göndereyim mi?"))
            #expect(mac.tasks == Array(names.prefix(2)), "the next one is done while the first waits for him")
            let two = try #require(chats.request(in: places[1]))
            try mac.says(line(two, names[1], need: "Siliyim mi?"))
            #expect(mac.tasks == Array(names.prefix(3)) && zip(places, ["Göndereyim mi?", "Siliyim mi?"]).allSatisfy { chats.book(of: $0).question?.question == $1 })
            try mac.says(#"{"type":"job"}"#)
            assistant.answer(true, in: places[0])
            assistant.answer(true, in: places[1])
            try mac.says(#"{"type":"done","task":"\#(two)","text":"İki."}"#)
            try mac.says(#"{"type":"done","task":"\#(one)","text":"Bir."}"#)
            try mac.answers(chats.request(in: places[2]), "Üç.")
            #expect(zip(places, ["Bir.", "İki.", "Üç."]).allSatisfy { chats.before(in: $0).map(\.answer) == [$1] } && chats.standing.isEmpty, "\(chats.standing)")
        }
    }

    @Test("a Mac is told how long ago he said what has waited in the line")
    func waited() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            for (words, chat) in zip(names, places).prefix(2) { assistant.ask(words, with: nil, in: chat) }
            try await Task.sleep(for: .milliseconds(120))
            try mac.answers(chats.request(in: places[0]), "Bir.")
            for _ in 0..<400 where mac.tasks.count < 2 { try await Task.sleep(for: .milliseconds(50)) }
            let sent = try mac.heard.filter { if case .task = $0 { true } else { false } }.map { try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode($0)) as? [String: Any]) }
            #expect(sent.count == 2 && (sent[1]["waited_ms"] as? Int ?? 0) >= 120, "\(sent)")
        }
    }

    @Test("a job that he has stopped does not come back with a line that was on its way")
    func stoppedJob() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(2) { assistant.ask(words, with: nil, in: chat) }
            let one = try #require(chats.request(in: places[0]))
            let line = #"{"type":"job","task":"\#(one)","job":{"id":"\#(one)","request":"\#(names[0])","steps":[]}}"#
            try mac.says(line)
            assistant.stop(in: places[0])
            try mac.says(line)
            #expect(mac.isStopped(one) && chats.request(in: places[0]) == nil && chats.standing[places[0]] == nil && chats.request(in: places[1]) != nil)
        }
    }

    /// A picture of nothing.
    private let added = Attachment(pictures: [Data([255, 216, 1])], text: "Deneme")
    private let takes = #"{"type":"at_once","count":3,"takes_attachments":true}"#

    @Test("what he adds goes to a Mac as soon as that has said that it takes it, and he reads that it is looked at")
    func attachments() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            assistant.ask(names[0], with: added, in: places[0])
            #expect(mac.tasks.isEmpty && assistant.phase == .working, "it has not said yet what it can do")
            try mac.says(takes)
            // and beside it at once
            assistant.ask(names[1], with: added, in: places[1])
            #expect(mac.tasks == Array(names.prefix(2)))
            let sent = try #require(try JSONSerialization.jsonObject(with: JSONEncoder().encode(ToMac.task(mac.errands[0]))) as? [String: Any])
            let attachment = try #require(sent["attachment"] as? [String: Any])
            #expect(attachment["pictures"] as? [String] == ["/9gB"] && attachment["text"] as? String == "Deneme")
            let one = try #require(chats.request(in: places[0])), two = try #require(chats.request(in: places[1]))
            for request in [one, two] { try mac.says(#"{"type":"working","task":"\#(request)","text":"Eki inceliyorum","doing":"reading"}"#) }
            #expect(assistant.status == "Eki inceliyorum" && chats.row(of: places[0])?.line == "Eki inceliyorum")
            // what he says meanwhile goes into it
            assistant.write("Bahşişi de say", with: nil, in: places[0])
            #expect(mac.heard.contains { if case .say(one, "Bahşişi de say") = $0 { true } else { false } })
            try mac.says(#"{"type":"heard","task":"\#(one)","count":1}"#)
            try mac.answers(one, "84,50 lira.")
            try mac.answers(two, "Fiş.")
            #expect(chats.before(in: places[0]).map(\.answer) == ["84,50 lira."] && chats.before(in: places[1]).map(\.answer) == ["Fiş."])
        }
    }

    @Test("a Mac from before is sent nothing that he has added, and he hears why", arguments: [#"{"type":"plans","plans":[]}"#, #"{"type":"at_once","count":3}"#])
    func attachmentsBefore(word: String) async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            assistant.ask(names[0], with: added, in: places[0])
            try mac.says(word)
            assistant.ask(names[1], with: added, in: places[1])
            assistant.ask(names[2], with: nil, in: places[2])
            #expect(mac.tasks == [names[2]] && places.prefix(2).allSatisfy { chats.before(in: $0).map(\.answer) == [Assistant.needsPhone] })
        }
    }

    @Test("after a break it is asked for once more with what he has added, but not before the Mac has said that it takes it")
    func attachmentsAfterABreak() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(takes)
            for (words, chat) in zip(names, places).prefix(2) { assistant.ask(words, with: added, in: chat) }
            mac.goes()
            mac.comes()
            #expect(mac.tasks.count == 2)
            try mac.says(takes)
            #expect(mac.tasks.count == 4 && Set(mac.tasks.suffix(2)) == Set(names.prefix(2)) && mac.errands.allSatisfy { $0.attachment == added })
            #expect(Set(mac.errands.map(\.id)).count == 2, "under the same numbers, by which the Mac knows them")
            // the one from before was put back there meanwhile
            mac.goes()
            mac.comes()
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(mac.tasks.count == 4 && places.prefix(2).allSatisfy { chats.before(in: $0).map(\.answer) == [Assistant.needsPhone] } && chats.standing.isEmpty)
        }
    }

    @Test("what is too much for a line is told, and the line goes on")
    func tooLarge() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(takes)
            // a line may have 8 MB, and a third more letters stand for the bytes of a picture
            assistant.ask(names[0], with: Attachment(pictures: [Data(count: 6_500_000)], text: ""), in: places[0])
            assistant.ask(names[1], with: Attachment(pictures: [Data(count: 5_500_000)], text: ""), in: places[1])
            #expect(mac.tasks == [names[1]] && chats.before(in: places[0]).map(\.answer) == [Assistant.tooLarge])
        }
    }

    @Test("another Mac does nothing again that the one before may have done")
    func anotherMac() async throws {
        let chats = assistant.chats, places = names.map { _ in UUID() }
        try await with { mac in
            try mac.says(#"{"type":"at_once","count":3}"#)
            for (words, chat) in zip(names, places).prefix(3) { assistant.ask(words, with: nil, in: chat) }
            let before = mac.tasks.count
            assistant.link.onReplacement()
            mac.goes()
            mac.comes()
            try mac.says(#"{"type":"at_once","count":3}"#)
            #expect(before == 3 && mac.tasks.count == 3 && chats.standing.isEmpty)
            #expect(places.prefix(3).allSatisfy { chats.before(in: $0).last?.answer.hasPrefix("Bunun olup olmadığını göremedim") == true })
        }
    }
}
