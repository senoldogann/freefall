import CryptoKit
import Foundation
import Looks
import Reflex
import Testing
import UIKit

@testable import Freefall

extension Chats {
    /// What was said and told last, whatever chat that was in.
    var last: Here.Before? { all.first.flatMap { before(in: $0.id).last } }
}

@MainActor
struct ChatsTests {
    private let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
    private let secret = Data((0..<32).map { UInt8($0) })
    private let start = Date(timeIntervalSince1970: 1_800_000_000)

    private func shelf() throws -> ChatShelf { try ChatShelf(in: folder, secret: secret) }

    private func open() throws -> Chats {
        let chats = Chats()
        try chats.open(shelf(), past: [])
        return chats
    }

    private func forgotten(_ words: [String], all: Bool) throws -> Forgotten {
        try JSONDecoder().decode(Forgotten.self, from: JSONSerialization.data(withJSONObject: ["words": words, "is_everything": all]))
    }

    private var picture: Data {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        return UIGraphicsImageRenderer(size: CGSize(width: 20, height: 40), format: format).jpegData(withCompressionQuality: 0.5) { $0.fill(CGRect(x: 0, y: 0, width: 20, height: 40)) }
    }

    @Test("a request stands in its chat with all that came of it, and is there again after the app was ended")
    func kept() async throws {
        let chats = try open(), chat = UUID()
        chats.begin("1", said: "deneme sayfasını oku", pictures: [], in: chat, at: start)
        #expect(chats.standing[chat] == .working(.thinking, since: start) && chats.request(in: chat) == "1")
        chats.working("1", "Deneme açılıyor", .opening)
        #expect(chats.standing[chat] == .usingPhone(since: start))
        chats.working("1", "", .thinking)
        #expect(chats.standing[chat] == .usingPhone(since: start), "the screen is his while he thinks between two steps")
        chats.working("1", "Sayfa okunuyor", .reading)
        chats.looked("1", at: picture, name: "Deneme, Sayfa")
        chats.working("1", "Düğmeye basılıyor", .pressing)
        chats.missed("1")
        chats.writing("1", "Üç satır")
        #expect(chats.book(of: chat).live.text == "Üç satır")
        chats.ended("1", "Üç satır var.", hasWorked: true)
        #expect(!chats.book(of: chat).live.isWriting && chats.standing[chat] == nil && chats.request(in: chat) == nil)
        await chats.write()

        let again = try open()
        #expect(again.all.map(\.title) == ["Deneme sayfasını oku"] && again.all.first?.line == "Üç satır var." && again.all.first?.hasWorked == true)
        let entries = again.book(of: chat).entries
        #expect(entries == chats.book(of: chat).entries && entries.count == 3)
        guard case let .steps(steps) = entries[1].kind, let seen = steps[1].picture else { Issue.record("\(entries)"); return }
        #expect(steps.map(\.state) == [.done, .done, .failed] && seen.width == 20 && seen.height == 40)
        #expect(await again.picture(seen, of: chat) == picture)
    }

    @Test("nobody reads the files without the key, and one cannot take the place of another")
    func sealed() throws {
        let shelf = try shelf()
        try shelf.write(["gizli deneme"], as: "a")
        let bytes = try Data(contentsOf: folder.appending(path: "a"))
        #expect(!String(decoding: bytes, as: UTF8.self).contains("gizli"))
        #expect(throws: (any Error).self) { try ChatShelf(in: folder, secret: Data(repeating: 9, count: 32)).read("a", as: [String].self) }
        try FileManager.default.copyItem(at: folder.appending(path: "a"), to: folder.appending(path: "b"))
        #expect(throws: (any Error).self) { try shelf.read("b", as: [String].self) }
        #expect(try folder.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
    }

    @Test("what he deletes is gone from the disk, with its pictures")
    func removed() async throws {
        let chats = try open(), chat = UUID(), other = UUID()
        for (request, place) in [("1", chat), ("2", other)] {
            chats.begin(request, said: "deneme", pictures: [picture], in: place, at: start)
            chats.ended(request, "Tamam.", hasWorked: true)
        }
        await chats.write()
        #expect(try shelf().names.count == 5)
        // while what was last said in it is still being written down
        chats.begin("3", said: "deneme", pictures: [], in: chat, at: start)
        chats.ended("3", "Tamam.", hasWorked: true)
        let writing = Task { await chats.write() }
        await Task.yield()
        chats.remove(chat)
        #expect(await writing.value)
        #expect(await chats.write())
        #expect(try shelf().names.allSatisfy { !$0.hasPrefix(chat.uuidString) } && shelf().names.count == 3)
        // iOS ended the app before the list knew of this one
        try shelf().write([ChatEntry(at: start, kind: .told("Tamam."))], as: UUID().uuidString)
        #expect(try open().all.map(\.id) == [other] && shelf().names.count == 3)
    }

    @Test("what cannot be written stays until it can, and what cannot be read is not written over")
    func trouble() async throws {
        let chats = try open(), chat = UUID()
        try FileManager.default.removeItem(at: folder)
        chats.begin("1", said: "deneme", pictures: [], in: chat, at: start)
        chats.ended("1", "Tamam.", hasWorked: true)
        #expect(await !chats.write())
        #expect(chats.before(in: chat).map(\.answer) == ["Tamam."])
        let shelf = try shelf()
        #expect(await chats.write())
        #expect(try open().before(in: chat).map(\.answer) == ["Tamam."])

        try shelf.write(["something else"], as: chat.uuidString)
        let again = try open()
        #expect(again.before(in: chat).isEmpty && shelf.names.contains(chat.uuidString + ".unread"))
        try shelf.write(["something else"], as: "index")
        #expect(throws: (any Error).self) { try open() }
        #expect(try shelf.read("index", as: [String].self) == ["something else"])
    }

    /// Everything in it is made up.
    @Test("what this version has written every later one can read")
    func written() throws {
        let entries = #"[{"id":"00000000-0000-0000-0000-000000000001","at":800000000,"kind":{"said":{"_0":"deneme","_1":[]}}}]"#
        #expect(throws: Never.self) { try JSONDecoder().decode([ChatEntry].self, from: Data(entries.utf8)) }
    }

    @Test("whoever thinks hears what was said in this chat and nothing of another")
    func context() throws {
        let chats = try open(), chat = UUID()
        for number in 1...8 {
            chats.begin("\(number)", said: "soru \(number)", pictures: [], in: chat, at: start)
            if number == 8 {
                chats.asked("8", Inquiry(question: "Göndereyim mi?", place: "Deneme", content: "Merhaba", yes: "Gönder", no: "Vazgeç"))
                chats.replied("8", .words("önce sil"))
            }
            chats.ended("\(number)", "cevap \(number)", hasWorked: number != 7)
        }
        chats.begin("9", said: "başka", pictures: [], in: UUID(), at: start)
        #expect(chats.before(in: chat).map(\.words) == ["soru 3", "soru 4", "soru 5", "soru 6", "soru 7", "soru 8\nönce sil"])
        #expect(chats.before(in: chat).map(\.answer).suffix(2) == ["cevap 7", "cevap 8"] && chats.before(in: UUID()).isEmpty)
        // what is under way has no answer yet
        #expect(chats.before(in: chats.all[0].id).isEmpty)
    }

    @Test("what was not meant for us leaves nothing, and a job that waits is found again after the app was ended")
    func droppedAndTakenUp() async throws {
        let chats = try open(), chat = UUID()
        chats.begin("1", said: "deneme", pictures: [], in: chat, at: start)
        chats.working("1", "Deneme açılıyor", .opening)
        chats.dropped("1")
        #expect(chats.all.isEmpty && chats.standing.isEmpty)
        chats.begin("2", said: "uzun iş", pictures: [], in: chat, at: start)
        await chats.write()
        let again = try open()
        #expect(again.all.first?.hasWorked == false, "nobody knows how it went")
        again.takeUp("2", said: "uzun iş")
        #expect(again.request(in: chat) == "2" && again.all.count == 1)
        again.ended("2", "Bitti.", hasWorked: true)
        #expect(again.before(in: chat).last == Here.Before(words: "uzun iş", answer: "Bitti."))
    }

    @Test("what he says too late for a request is taken back, so that it can be asked for anew")
    func tooLate() throws {
        let chats = try open(), chat = UUID()
        chats.begin("1", said: "sayfayı anlat", pictures: [], in: chat, at: start)
        chats.said("1", "kısa olsun")
        chats.heard("1", 1)
        #expect(chats.takeBack("1") == nil)
        for words in ["bir de tarihini yaz", "sonra kapat"] { chats.said("1", words) }
        #expect(chats.takeBack("1") == "bir de tarihini yaz\nsonra kapat" && chats.takeBack("1") == nil)
        // one more came while the one before it was on its way to whoever is at it
        for words in ["hızlı ol", "başlığı da yaz"] { chats.said("1", words) }
        chats.heard("1", 1)
        #expect(chats.takeBack("1") == "başlığı da yaz")
        chats.ended("1", "Anlattım.", hasWorked: true)
        #expect(chats.before(in: chat) == [Here.Before(words: "sayfayı anlat\nkısa olsun\nhızlı ol", answer: "Anlattım.")] && chats.chat(of: "1") == chat)
    }

    @Test("what came of it after all stands where nobody knew, and does not end what he has asked for since")
    func late() throws {
        let chats = try open(), chat = UUID()
        chats.begin("1", said: "deneme", pictures: [], in: chat, at: start)
        chats.ended("1", "Bağlantı koptu.", hasWorked: false)
        chats.begin("2", said: "başka", pictures: [], in: chat, at: start)
        chats.toldLate("1", "Yapıldı.", hasWorked: true)
        #expect(chats.request(in: chat) == "2" && chats.before(in: chat) == [Here.Before(words: "deneme", answer: "Yapıldı.")] && chats.all[0].hasWorked == nil)
        chats.ended("2", "Bağlantı koptu.", hasWorked: false)
        chats.toldLate("2", "Bu da oldu.", hasWorked: true)
        #expect(chats.all[0].line == "Bu da oldu." && chats.all[0].hasWorked == true && chats.before(in: chat).map(\.answer) == ["Yapıldı.", "Bu da oldu."])
    }

    @Test("who looks something up stands there until the next request, and his notes stay")
    func helpers() async throws {
        let chats = try open(), chat = UUID()
        func told(_ line: String) throws -> [FromMac.Helper] { try #require(JSONDecoder().decode(FromMac.self, from: Data(line.utf8)).helpers) }
        chats.begin("1", said: "üç şehirde otel bak", pictures: [], in: chat, at: start)
        chats.helpers("1", try told(#"{"type":"helpers","helpers":[{"name":"Roma","line":"İnternette arıyor","state":"running","seconds":3},{"name":"Floransa","line":"","state":"waiting","seconds":0}]}"#))
        let book = chats.book(of: chat), first = book.helpers
        guard first.count == 2, case let .running(since) = first[0].state else { Issue.record("\(first)"); return }
        #expect(first[1].state == .waiting && abs(since.timeIntervalSinceNow + 3) < 1)
        chats.helpers("1", try told(#"{"type":"helpers","helpers":[{"name":"Roma","line":"Üç otel buldu","state":"done","seconds":8},{"name":"Floransa","line":"Düşünüyor","state":"running","seconds":1}]}"#))
        #expect(book.helpers.map(\.id) == first.map(\.id) && book.helpers[0].state == .done(seconds: 8))
        chats.note("1", from: "Roma", to: "*", "Şehir vergisi fiyatta yok.")
        chats.ended("1", "Roma en uygunu.", hasWorked: true)
        #expect(book.helpers.count == 2)
        await chats.write()
        chats.begin("2", said: "onu takvime yaz", pictures: [], in: chat, at: start)
        #expect(chats.book(of: chat).helpers.isEmpty)
        #expect(try open().book(of: chat).entries.contains { if case .note("Roma", "herkese", "Şehir vergisi fiyatta yok.") = $0.kind { true } else { false } })
    }

    @Test("the list from before there were chats is taken over once")
    func takenOver() throws {
        let old = Turn(id: UUID(), request: "eski deneme", result: "Yapıldı.", hasWorked: true, date: start)
        let chats = Chats()
        try chats.open(shelf(), past: [old])
        #expect(chats.all.map(\.title) == ["Eski deneme"] && chats.last == Here.Before(words: "eski deneme", answer: "Yapıldı."))
        // the old file is thrown away at once, and iOS may end the app right after it
        #expect(try open().last == Here.Before(words: "eski deneme", answer: "Yapıldı."))
    }

    @Test("what the memory has forgotten is not to be read in a chat either")
    func forgets() async throws {
        let chats = try open(), chat = UUID(), other = UUID()
        for (request, words, answer, place) in [("1", "deneme mavi", "Tamam.", chat), ("2", "deneme gri", "Oldu.", chat), ("3", "deneme", "Zümrüt bulundu.", other)] {
            chats.begin(request, said: words, pictures: [], in: place, at: start)
            chats.ended(request, answer, hasWorked: true)
        }
        chats.forget(try forgotten(["mavi", "zümrüt"], all: false))
        #expect(chats.all.map(\.id) == [chat] && chats.all[0].title == "Deneme gri" && chats.before(in: chat).map(\.words) == ["deneme gri"])
        chats.forget(try forgotten([], all: true))
        await chats.write()
        #expect(chats.all.isEmpty)
        #expect(try open().all.isEmpty)
    }

    @Test("groups keep their chats, and leave them when they are taken apart")
    func groups() async throws {
        let chats = try open(), chat = UUID(), group = ChatGroup(name: "İş", glyph: .list, tint: .blue)
        chats.begin("1", said: "deneme", pictures: [], in: chat, at: start)
        chats.put(group)
        chats.move(chat, to: group.id)
        await chats.write()
        let again = try open()
        #expect(again.groups == [group] && again.all[0].group == group.id)
        again.takeApart(group.id)
        #expect(again.groups.isEmpty && again.all[0].group == nil)
    }

    @Test("behind other apps he goes on with the last chat for five minutes, unless something is under way in it")
    func talkedOf() {
        var last = ChatSummary(id: UUID(), title: "Deneme", isNamed: false, group: nil, line: "", at: start, hasWorked: true, request: "1")
        #expect(TalkedOf.chat(after: last, at: start.addingTimeInterval(299)) == last.id)
        #expect(TalkedOf.chat(after: last, at: start.addingTimeInterval(301)) == nil && TalkedOf.chat(after: nil, at: start) == nil)
        last.hasWorked = nil
        #expect(TalkedOf.chat(after: last, at: start) == nil)
    }
}
