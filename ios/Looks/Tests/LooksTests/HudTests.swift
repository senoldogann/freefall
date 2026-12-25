import Testing

@testable import Looks

@Suite("The altitude of the look Gece Uçuşu")
struct HudTests {
    @Test("stands still on its digits, without zeros in front", arguments: [(0.0, "0"), (50, "50"), (100, "100"), (800, "800"), (1720, "1720"), (4000, "4000")])
    func resting(metres: Double, number: String) {
        let drums = HudDrum.all(showing: metres)
        #expect(drums.allSatisfy { $0.turned == 0 })
        #expect(drums.reversed().flatMap(\.seen).map { "\($0.digit)" }.joined() == number)
    }

    @Test("a digit turns only while the one behind it goes from 9 to 0")
    func turning() {
        #expect(HudDrum.all(showing: 1725).map(\.turned) == [0, 0.5, 0, 0])
        #expect(HudDrum.all(showing: 1795).map(\.turned) == [0, 0.5, 0.5, 0])
        #expect(HudDrum.all(showing: 1995).map(\.turned) == [0, 0.5, 0.5, 0.5])
        // the first digit of a longer number comes in from above
        #expect(HudDrum.all(showing: 995).last?.seen.map(\.digit) == [1])
    }
}
