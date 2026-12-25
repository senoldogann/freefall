import Testing

@testable import Looks

@Suite("The display of the look Nokta")
struct DotsTests {
    private static let sign = DotsPicture(["o.#", "...", "#.#"], large: 0.9, redSize: 2)

    @Test("a picture that is written down dot by dot has its red dot where it was written")
    func written() {
        #expect(Self.sign.red == [-1, -1] && Self.sign.sizes == [0, 0, 0.9, 0, 0, 0, 0.9, 0, 0.9])
    }

    @Test("every change ends in the next picture, from another one and from nothing", arguments: [DotsPicture(["...", ".o.", "..."], large: 0.9, redSize: 1), .zero])
    func change(from start: DotsPicture) {
        #expect((start + (Self.sign - start) - Self.sign).magnitudeSquared < 1e-12)
    }

    @Test("the wave begins in the middle and leaves nothing out")
    func wave() throws {
        let change = DotsPicture(columns: 23, core: 23, rows: 23, red: .zero, redSize: 1) { _ in 1 }
        let early = try #require(DotsRipple.part(of: change, after: 0.1))
        #expect(early.sizes[23 * 11 + 11] > 0.5 && early.sizes[0] == 0)
        #expect(DotsRipple.part(of: change, after: 1) == nil && DotsRipple.part(of: .zero, after: 0) == nil)
    }
}
