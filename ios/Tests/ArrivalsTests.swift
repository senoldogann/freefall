import CoreLocation
import Foundation
import Testing

@testable import Freefall

/// Invented places, and nothing here asks iOS where the phone is.
@Suite("When he has arrived at a place or left it")
struct ArrivalsTests {
    private let start = Date(timeIntervalSinceReferenceDate: 800_000_000)

    private func later(_ seconds: TimeInterval) -> Date { start.addingTimeInterval(seconds) }

    @Test("crossing the edge after a while on the other side is an arrival or a leaving")
    func crossing() {
        let away = Side(isInside: false, since: start)
        let arrived = Side.after(away, isInside: true, at: later(3600))
        #expect(arrived.edge == .arrive && arrived.side == Side(isInside: true, since: later(3600)))
        let left = Side.after(arrived.side, isInside: false, at: later(7200))
        #expect(left.edge == .leave && !left.side.isInside)
    }

    @Test("a phone that wavers at the edge arrives once")
    func wavering() {
        var side = Side(isInside: false, since: start)
        var edges: [PlaceEdge] = []
        for (seconds, isInside) in [(3600.0, true), (3620, false), (3640, true), (3700, false), (3760, true)] {
            let next = Side.after(side, isInside: isInside, at: later(seconds))
            side = next.side
            edges += next.edge.map { [$0] } ?? []
        }
        #expect(edges == [.arrive])
    }

    @Test("who stands there while it is planned has not arrived, and nobody knows of one whose side is unknown")
    func thereAlready() {
        let there = Side(isInside: true, since: .distantPast)
        #expect(Side.after(there, isInside: true, at: start).edge == nil)
        #expect(Side.after(there, isInside: false, at: start).edge == .leave)
        #expect(Side.after(nil, isInside: true, at: start).edge == nil)
    }

    @Test("a place holds whoever is within the circle")
    func circle() {
        let spot = Spot(latitude: 10, longitude: 10)
        #expect(spot.holds(CLLocation(latitude: 10.001, longitude: 10)))
        #expect(!spot.holds(CLLocation(latitude: 10.01, longitude: 10)))
    }

    @Test("only the places of plans are watched")
    func needed() {
        let watched = [Watched(place: "home", edge: .arrive), Watched(place: "home", edge: .leave), Watched(place: "work", edge: .leave)]
        #expect(Watched.places(watched) == ["home", "work"])
        #expect(Watched.places([]).isEmpty)
    }

    @Test("of one place and one way only the last is still to be said, and none for longer than two days")
    func waiting() {
        let first = Arrival(place: "home", edge: .arrive, at: start)
        let second = Arrival(place: "home", edge: .arrive, at: later(60))
        let other = Arrival(place: "work", edge: .leave, at: later(30))
        #expect(Arrival.waiting([first, other], adding: second, at: later(60)) == [other, second])
        #expect(Arrival.waiting([other, second], adding: nil, at: later(2 * 24 * 60 * 60 + 45)) == [second])
    }

    @Test("a plan of a place is read as the Mac and the engine tell it, and one of a time as before")
    func told() throws {
        let line = #"[{"id":1001,"when":"Eve varınca","task":"Deneme","watch":{"place":"home","edge":"arrive"}},{"id":1,"when":"Her gün 08:00","task":"Deneme"}]"#
        let plans = try JSONDecoder().decode([Plan].self, from: Data(line.utf8))
        #expect(plans.compactMap(\.watch) == [Watched(place: "home", edge: .arrive)])
        let row = #"{"id":1001,"task":"Deneme","when":"Eve varınca","slots":[],"watch":{"place":"home","edge":"arrive"}}"#
        #expect(try JSONDecoder().decode(KeptPlans.Row.self, from: Data(row.utf8)).plan.watch?.edge == .arrive)
    }

    @Test("the Mac hears which place, which way and how long ago, and no more")
    func wire() throws {
        let line = try JSONEncoder().encode(ToMac.reached(Watched(place: "home", edge: .leave), ago: 12))
        let fields = try #require(JSONSerialization.jsonObject(with: line) as? [String: Any])
        #expect(Set(fields.keys) == ["type", "place", "edge", "ago"])
        #expect(fields["type"] as? String == "reached" && fields["edge"] as? String == "leave" && fields["ago"] as? Int == 12)
    }
}
