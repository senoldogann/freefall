import Foundation
import Looks
import Testing

@testable import Freefall

/// Invented places again, and a file of its own instead of the phone's.
@Suite("When a place is forgotten")
struct ForgettingPlaceTests {
    private let start = Date(timeIntervalSinceReferenceDate: 800_000_000)

    private var two: KeptPlaces {
        var kept = KeptPlaces()
        for (name, latitude) in [("home", 11.25), ("work", 12.5)] {
            kept.spots[name] = Spot(latitude: latitude, longitude: 10)
            kept.sides[name] = Side(isInside: false, since: start)
            kept.waiting.append(Arrival(place: name, edge: .arrive, at: start))
        }
        return kept
    }

    @Test("nothing of it is left in the file, and the other one stays")
    func file() throws {
        let url = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).json")
        defer { try? FileManager.default.removeItem(at: url) }
        let file = KeptFile<KeptPlaces>(at: url)
        var kept = two
        try file.put(kept)
        kept.forget("home")
        try file.put(kept)
        let text = try String(contentsOf: url, encoding: .utf8)
        #expect(!text.contains("home") && !text.contains("11.25"))
        #expect(text.contains("work") && text.contains("12.5"))
        #expect(kept.waiting.map(\.place) == ["work"])
    }

    @Test("iOS stops watching it, though a plan still needs it")
    func watching() {
        var kept = two
        #expect(kept.unwanted(["home", "work"], needed: ["home", "work"]).isEmpty)
        kept.forget("home")
        #expect(kept.unwanted(["home", "work"], needed: ["home", "work"]) == ["home"])
        #expect(kept.unwanted(["work"], needed: []) == ["work"])
    }

    @Test("what iOS still tells of it is not written down again")
    func lateCrossing() {
        var kept = two
        kept.forget("home")
        let before = kept
        #expect(kept.crossed("home", isInside: true, at: start.addingTimeInterval(3600), now: start.addingTimeInterval(3600)) == nil)
        #expect(kept == before)
        #expect(kept.crossed("work", isInside: true, at: start.addingTimeInterval(3600), now: start.addingTimeInterval(3600)) == .arrive)
    }

    @Test("he is told how many plans need it, and the page of the plans says of each that the place is unknown")
    @MainActor
    func plans() {
        let watched = [Watched(place: "home", edge: .arrive), Watched(place: "home", edge: .leave), Watched(place: "work", edge: .leave)]
        #expect(Watched.count(of: "home", in: watched) == 2)
        #expect(Watched.count(of: "yazlık", in: watched) == 0)
        #expect(Arrivals.consequence(plans: 2).contains("2"))
        #expect(Watched.when("Eve varınca", of: watched[0], known: ["work"]) != "Eve varınca")
        #expect(Watched.when("Eve varınca", of: watched[0], known: ["home"]) == "Eve varınca")
        // nobody can say that it is unknown while the places cannot be read
        #expect(Watched.when("Eve varınca", of: watched[0], known: nil) == "Eve varınca")
        #expect(Watched.when("Her gün 08.00", of: nil, known: []) == "Her gün 08.00")
    }
}
