import Foundation
import Testing

@testable import Reflex

@Suite("What is around him")
struct NearbyTests {
    private func place(_ name: String, _ distance: Double) -> NearbyPlace { NearbyPlace(name: name, street: nil, distance: distance) }

    @Test func theNearestComesFirstWithItsStreet() {
        let first = NearbyPlace(name: "Yliopiston Apteekki", street: "Mannerheimintie", distance: 63)
        #expect(Nearby.answer([place("Apteekki CityCenter", 1_540), first], word: "eczane") == "En yakını Yliopiston Apteekki, 60 metre, Mannerheimintie. Diğerleri: Apteekki CityCenter, 1,5 kilometre.")
    }

    @Test func whatIsFarAwayOrTheSameAgainIsLeftOut() {
        #expect(Nearby.answer([place("Eczane", 2_700_000)], word: "eczane") == "Yakınlarda eczane bulamadım.")
        #expect(Nearby.answer([], word: "eczane") == "Yakınlarda eczane bulamadım.")
        let many = [place("Posti", 230), place("Posti", 298), place("Otto", 300), place("Otto", 310), place("Alepa", 400), place("Neste", 500)]
        #expect(Nearby.answer(many, word: "x") == "En yakını Posti, 230 metre. Diğerleri: Otto, 300 metre; Alepa, 400 metre.")
    }

    @Test(arguments: [(0.0, "10 metre"), (74, "70 metre"), (994, "990 metre"), (997, "1 kilometre"), (1_000, "1 kilometre"), (1_449, "1,4 kilometre"), (12_030, "12 kilometre")])
    func distances(meters: Double, said: String) { #expect(Nearby.distance(meters) == said) }

    @Test func theOrderIsRead() throws {
        let order = { (text: String) in try JSONDecoder().decode(WireOrder.self, from: Data(#"{"kind":"near","text":"\#(text)"}"#.utf8)).order(in: .current) }
        #expect(try order("eczane") == .near("eczane") && order(" ") == nil)
        // where he is, is nobody's business who only holds a locked phone
        #expect(!Order.near("eczane").isHarmless)
    }

    private static let turkish = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
        return Reflex(calendar: calendar)
    }()

    @Test(arguments: [
        ("en yakın eczane nerede", "eczane"),
        ("Yakında market var mı", "market"),
        ("yakındaki bakkal nerede", "bakkal"),
        ("en yakın otobüs durağı lazım", "otobüs durağı"),
        ("en yakın durağa kaç metre", "durak"),
        ("en yakın taksi durağı nerede", "taksi durağı"),
        ("en yakın petrol istasyonu nerede", "benzinlik"),
        ("yakındaki benzinlik yani akaryakıt istasyonu nerede", "benzinlik"),
        ("pardon en yakın eczane neredeydi", "eczane"),
        ("yok yok eczane değil en yakın hastane nerede", "hastane"),
        ("şey yakınımda eczane var mı", "eczane"),
        ("şu an yakınımdaki eczaneleri sayar mısın", "eczane"),
        ("bana en yakın eczaneyi göster", "eczane"),
        ("en yakın metro nerede", "metro"),
        ("en yakın otel nerede", "otel"),
        ("en yakın eczaneye bakabilir misin", "eczane"),
    ])
    func aKindOfPlaceInTheListIsUnderstood(sentence: String, word: String) {
        #expect(Self.turkish.order(for: sentence, now: .now) == .near(word))
    }

    @Test(arguments: [
        "en yakın kuyumcu nerede",
        "en yakın arkadaşım Zeynep ne yapıyormuş",
        "en yakın eczane olmayan bir yeri bul",
        "en yakın eczaneyi favorilere ekle",
        "en yakın marketin telefon numarasını ver",
        "en yakın otoparkın fiyatını söyle",
        "en yakın durağa gitmek istiyorum yani beni oraya götür",
        "en yakın eczane nerede ve saat kaç",
        "saat kaç ve en yakın market nerede",
        "Ankara'ya en yakın otel nerede",
        "işyerime en yakın spor salonu hangisi",
        "otele en yakın eczane nerede",
        "havaalanına en yakın otopark nerede",
        "Zeynep'in evine en yakın bakkal nerede",
        "en yakın eczaneye nasıl giderim",
        "en yakın eczaneye nasıl gidilir",
        "en yakın metro istasyonuna nasıl giderim yani nerede",
        "en yakın büyük market nerede",
        "en yakın market nerede pardon büyük market",
        "en yakın ucuz otopark nerede",
        "en yakın açık eczane nerede",
        "en yakın kafeye yürüyerek kaç dakika",
        "en yakın markete yol tarifi ver",
    ])
    func anotherKindOrAnotherRequestIsLeftToTheModel(sentence: String) {
        #expect(Self.turkish.order(for: sentence, now: .now) == nil)
    }

    @Test func everyKindInTheListIsFoundByItsOwnWord() {
        #expect(NearbyKinds.all.count >= 20)
        #expect(Set(NearbyKinds.words).count == NearbyKinds.words.count)
        for word in NearbyKinds.words {
            #expect(Self.turkish.order(for: "en yakın \(word) nerede", now: .now) == .near(word), "\(word)")
            #expect(Self.turkish.order(for: "yakında \(word) var mı", now: .now) == .near(word), "\(word)")
        }
    }
}
