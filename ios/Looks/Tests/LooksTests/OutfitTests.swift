import Foundation
import Looks
import Testing

@Suite("What travels to the lock screen")
struct OutfitTests {
    @Test("an activity from before there were looks is shown in the first one")
    func old() throws {
        let state = try decode(IslandState.self, #"{"phase":"working","text":"WhatsApp açılıyor","altitude":0.43}"#)
        #expect(state.phase == .working && state.text == "WhatsApp açılıyor" && state.outfit == .first)
        #expect(Look.named(state.outfit.look) == .altimeter)
    }

    @Test("a look or a family that is gone falls back to the first look and its own letters")
    func gone() throws {
        let state = try decode(IslandState.self, #"{"phase":"asking","text":"","altitude":0,"outfit":{"look":"vanished","family":"papyrus","isDark":false}}"#)
        #expect(Look.named(state.outfit.look) == .altimeter)
        #expect(state.outfit.family == nil && !state.outfit.isDark)
    }

    @Test("an alarm from before there were looks still rings")
    func oldAlarm() throws {
        let note = try decode(AlarmNote.self, #"{"isTimer":true}"#)
        #expect(note.isTimer && note.outfit == .first)
    }

    @Test("a question of the Mac, which leaves the word for no to the phone, can be read")
    func questionOfTheMac() throws {
        let need = try decode(Inquiry.self, #"{"question":"Giriş yapman gerekiyor","place":"Trendyol","content":"Bitince devam ederim.","yes":"Devam"}"#)
        #expect(need.no == "Vazgeç" && need.yes == "Devam")
        let own = Inquiry(question: "Onu mu dedin?", place: "", content: "Ali", yes: "Evet", no: "Hayır")
        #expect(try JSONDecoder().decode(Inquiry.self, from: JSONEncoder().encode(own)) == own)
    }

    @Test("the state fits comfortably inside Apple's 4 KB Live Activity limit")
    func payloadBudget() throws {
        let inquiry = Inquiry(question: "Göndereyim mi?", place: "Ali, WhatsApp", content: "Geliyorum", yes: "Gönder", no: "Vazgeç")
        let state = IslandState(phase: .asking, text: "Göndereyim mi?", altitude: 0.2, inquiry: inquiry, outfit: Outfit(look: Look.altimeter.id, family: .grotesk, isDark: true), doing: nil)
        let data = try JSONEncoder().encode(state)
        // iOS takes 4 KB in all
        #expect(data.count < 1_000)
    }

    @Test("a choice that is gone falls back, too")
    func taste() throws {
        let defaults = try #require(UserDefaults(suiteName: "looks-tests"))
        defer { defaults.removePersistentDomain(forName: "looks-tests") }
        #expect(Taste.stored(in: defaults) == Taste(look: Look.altimeter.id, family: nil, size: .system))
        defaults.set("vanished", forKey: Taste.lookKey)
        defaults.set("papyrus", forKey: Taste.familyKey)
        defaults.set("gigantic", forKey: Taste.sizeKey)
        #expect(Look.named(Taste.stored(in: defaults).look) == .altimeter)
        #expect(Taste.stored(in: defaults).family == nil && Taste.stored(in: defaults).size == .system)
    }

    private func decode<Value: Decodable>(_ type: Value.Type, _ json: String) throws -> Value { try JSONDecoder().decode(type, from: Data(json.utf8)) }
}
