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
}
