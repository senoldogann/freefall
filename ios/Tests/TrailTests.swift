import Foundation
import Looks
import Reflex
import SwiftUI
import Testing

@testable import Freefall

struct TrailTests {
    private static let start = ContinuousClock.now

    private func time(_ seconds: Double) -> ContinuousClock.Instant { Self.start + .seconds(seconds) }

    private func step(_ at: Double, _ what: String, _ doing: Doing) -> Trail.Step { Trail.Step(at: at, what: what, doing: doing) }

    /// A request of four steps and a question, ended as it says.
    private func done(_ turn: UUID, request: String = "a1") -> Trails {
        var trails = Trails()
        trails.begin(request, said: "deneme bileti al", at: time(0))
        trails.working(request, "Düşünüyor", .thinking, at: time(0.5))
        trails.working(request, "Safari açılıyor", .opening, at: time(1.5))
        trails.working(request, "Gün: yazılıyor", .writing, at: time(3))
        trails.working(request, "Saat: yazılıyor", .writing, at: time(4))
        trails.working(request, "Düşünüyor", .thinking, at: time(5))
        trails.working(request, "Al: seçiliyor", .pressing, at: time(7))
        trails.asked(request, "118,80 € ödeyeyim mi?", at: time(8))
        trails.replied(request, isGiven: true, at: time(9))
        trails.end(request, turn: turn, "Bilet alındı. Kodu postanda.", hasWorked: true, at: time(10))
        return trails
    }

    private func forgotten(_ words: [String], all: Bool) throws -> Forgotten {
        let bytes = try JSONSerialization.data(withJSONObject: ["words": words, "is_everything": all])
        return try JSONDecoder().decode(Forgotten.self, from: bytes)
    }

    @Test("the steps, the thoughts, the question with his reply and the end are kept with their seconds")
    func kept() throws {
        let turn = UUID()
        let trail = try #require(done(turn).of(turn: turn))
        #expect(trail.steps.map(\.at) == [1.5, 3, 4, 7] && trail.thoughts == [0.5...1.5, 5...7])
        #expect(trail.questions == [.init(at: 8, question: "118,80 € ödeyeyim mi?", reply: .init(at: 9, isGiven: true))])
        #expect(trail.end == .init(at: 10, text: "Bilet alındı. Kodu postanda.", hasWorked: true))
        #expect(trail.recount == .init(id: "a1", said: "deneme bileti al", told: "Bilet alındı. Kodu postanda.", steps: [.init(at: 1.5, what: "Safari açılıyor"), .init(at: 3, what: "Gün: yazılıyor"), .init(at: 4, what: "Saat: yazılıyor"), .init(at: 7, what: "Al: seçiliyor")]))
    }

    @Test("his word, the question, the reply and the end are the app's own, around what the steps were")
    func certain() throws {
        let turn = UUID()
        var trails = done(turn)
        let descent = try #require(trails.of(turn: turn)?.descent)
        #expect(descent.moments.map(\.what) == ["Söyledin", "Safari açıldı", "2 alan yazıldı", "Sana soruldu", "Evet dedin", "Bitti"])
        #expect(descent.moments.map(\.kind) == [.said, .step, .step, .asked, .yes, .landed])
        #expect(descent.moments.map(\.at) == [0, 1.5, 3, 8, 9, 10])
        #expect(descent.moments[3].more == "118,80 € ödeyeyim mi?" && descent.moments[5].more == "Bilet alındı" && descent.steps == 4)
        // the better words take the place of the app's own, and of nothing else
        trails.named("a1", [.init(at: 3, what: "Form dolduruldu", more: "gün, saat")])
        #expect(trails.of(turn: turn)?.descent?.moments.map(\.what) == ["Söyledin", "Form dolduruldu", "Sana soruldu", "Evet dedin", "Bitti"])
    }

    @Test("a no and a failure are told as such, and a long end is cut at a word")
    func failed() throws {
        var trails = Trails()
        let turn = UUID()
        trails.begin("a1", said: "deneme", at: time(0))
        trails.asked("a1", "Göndereyim mi?", at: time(1))
        trails.replied("a1", isGiven: false, at: time(2))
        trails.end("a1", turn: turn, "Onayını alamadığım için bu mesajı kimseye göndermedim.", hasWorked: false, at: time(3))
        let moments = try #require(trails.of(turn: turn)?.descent?.moments)
        #expect(moments.map(\.what) == ["Söyledin", "Sana soruldu", "Hayır dedin", "Olmadı"] && moments.map(\.kind).suffix(2) == [.no, .failed])
        #expect(moments[3].more == "Onayını alamadığım için bu mesajı…" && moments[3].more.count == 34)
        #expect(Trail.cut("kısa", to: 34) == "kısa" && Trail.cut(String(repeating: "a", count: 40), to: 34).count == 34)
    }

    @Test("digits that others must not see are not in the picture", arguments: [
        ("Kart sonu 4242 ile ödeyeyim mi?", "Kart sonu … ile ödeyeyim mi?"), ("Sipariş KS-62123 verildi", "Sipariş KS-… verildi"), ("Numaram 040 123 45 67, ara", "Numaram …, ara"),
        ("22 Mart 2027, 07.16, 118,80 €", "22 Mart 2027, 07.16, 118,80 €"), ("IBAN …1326, …2027", "IBAN …, …"),
    ])
    func shareable(text: String, shown: String) throws {
        #expect(Trail.shareable(text) == shown)
        var trails = Trails()
        let turn = UUID()
        trails.begin("a1", said: text, at: time(0))
        trails.asked("a1", text, at: time(1))
        trails.end("a1", turn: turn, text, hasWorked: true, at: time(2))
        let descent = try #require(trails.of(turn: turn)?.descent)
        #expect(descent.said == shown && descent.moments.map(\.more).filter { !$0.isEmpty }.allSatisfy { $0 == Trail.cut(shown, to: 34) })
    }

    @Test("without anybody who thinks, each app is named and between two of them what was done most")
    func named() {
        let moments = Trail.named([
            step(1, "Safari açılıyor", .opening), step(2, "Sayfa okunuyor", .reading), step(3, "Sayfa okunuyor", .reading), step(4, "Ad: yazılıyor", .writing),
            step(5, "Geri dönülüyor", .opening), step(6, "Notlar açılıyor", .opening), step(7, "Bekleniyor", .waiting), step(8, "Metin: yazılıyor", .writing),
            step(9, "Safari açılıyor", .opening), step(10, "Seçiliyor", .pressing),
        ])
        #expect(moments.map(\.what) == ["Safari açıldı", "2 sayfa okundu", "Notlar açıldı", "Bir alan yazıldı"])
        #expect(moments.map(\.at) == [1, 2, 6, 8] && moments.allSatisfy { $0.kind == .step && $0.more.isEmpty })
    }

    @Test("at most seven, and the openings stay")
    func seven() {
        let steps = (0..<6).flatMap { number -> [Trail.Step] in
            let at = Double(number * 10)
            return [step(at, "Uygulama \(number) açılıyor", .opening)] + (0...number).map { step(at + 1 + Double($0), "Seçiliyor", .pressing) }
        }
        let moments = Trail.named(steps)
        #expect(moments.map(\.what) == ["Uygulama 0 açıldı", "Uygulama 1 açıldı", "Uygulama 2 açıldı", "Uygulama 3 açıldı", "Uygulama 4 açıldı", "Uygulama 5 açıldı", "6 seçim yapıldı"])
    }

    @Test("a request that went on after the line was gone has one, with the gap in it")
    func gap() throws {
        var trails = Trails()
        let turn = UUID()
        trails.begin("a1", said: "deneme", at: time(0))
        trails.working("a1", "Düşünüyor", .thinking, at: time(1))
        trails.lostLine(at: time(2))
        trails.begin("a1", said: "deneme", at: time(30))
        trails.working("a1", "Seçiliyor", .pressing, at: time(40))
        trails.end("a1", turn: turn, "Tamam.", hasWorked: true, at: time(41))
        trails.working("a1", "Seçiliyor", .pressing, at: time(42))
        let trail = try #require(trails.of(turn: turn))
        #expect(trail.thoughts == [1...2] && trail.steps.map(\.at) == [40] && trails.all.count == 1)
    }

    @Test("only the last twenty are kept, and each goes with its entry of the past")
    func goes() throws {
        var trails = Trails()
        for number in 0..<25 { trails.begin("\(number)", said: "deneme", at: time(0)) }
        #expect(trails.all.map(\.request) == (5..<25).map(String.init))
        let turn = UUID()
        trails = done(turn)
        trails.keep(turns: [turn])
        #expect(trails.of(turn: turn) != nil)
        trails.keep(turns: [])
        #expect(trails.all.isEmpty)
        // "Hepsini unut", and a word that stands only in a step
        trails = done(turn)
        trails.forget(try forgotten([], all: true))
        #expect(trails.all.isEmpty)
        trails = done(turn)
        trails.forget(try forgotten(["zümrüt"], all: false))
        #expect(trails.all.count == 1)
        trails.forget(try forgotten(["Safari"], all: false))
        #expect(trails.all.isEmpty)
    }

    @Test("whoever thinks is asked once, and not about what had no step")
    func once() {
        let turn = UUID()
        var trails = done(turn)
        let first = trails.ask(turn: turn), second = trails.ask(turn: turn)
        #expect(first?.request == "a1" && second == nil)
        var none = Trails()
        none.begin("a2", said: "deneme", at: time(0))
        none.end("a2", turn: turn, "Tamam.", hasWorked: true, at: time(1))
        let empty = none.ask(turn: turn)
        #expect(empty == nil)
    }

    @Test("an older Mac never says that it names them, and what is sent to one that does")
    func messages() throws {
        let decoded = try JSONDecoder().decode(FromMac.self, from: Data(#"{"type":"recounted","id":"a1","moments":[{"at":1.5,"what":"Safari açıldı","more":""}]}"#.utf8))
        #expect(decoded.type == .recounted && decoded.id == "a1" && decoded.moments == [.init(at: 1.5, what: "Safari açıldı", more: "")])
        #expect(try JSONDecoder().decode(FromMac.self, from: Data(#"{"type":"recounts"}"#.utf8)).type == .recounts)
        let turn = UUID()
        let recount = try #require(done(turn).of(turn: turn)).recount
        let line = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(ToMac.recount(recount))) as? [String: Any])
        #expect(line["type"] as? String == "recount" && line["id"] as? String == "a1" && line["said"] as? String == "deneme bileti al" && (line["steps"] as? [Any])?.count == 4)
        let hello = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(ToMac.hello(nonce: "00", isPaired: true, hasIntroduction: false))) as? [String: Any])
        #expect(hello["shows_steps"] as? Bool == true)
    }

    @MainActor
    @Test("what is shared is a PNG of 1320 by 2868 pixels")
    func png() throws {
        let turn = UUID()
        let descent = try #require(done(turn).of(turn: turn)?.descent)
        let made = SharedPicture(descent, in: EnvironmentValues())
        let shared = try #require(made)
        let image = try #require(UIImage(data: shared.png)?.cgImage)
        #expect(image.width == 1320 && image.height == 2868)
    }
}
