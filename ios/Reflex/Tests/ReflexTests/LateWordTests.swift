import Testing
@testable import Reflex

@Suite("A word that is not written down yet")
struct LateWordTests {
    private static func isMissing(_ from: Int, _ to: Int, word: Int?, asked: Int) -> Bool {
        LateWord.isMissing(from: .milliseconds(from), to: .milliseconds(to), lastWord: word.map { .milliseconds($0) }, asked: asked)
    }

    @Test func aWordAloneIsAskedForOnceItShouldStandThere() {
        #expect(Self.isMissing(1_000, 650, word: nil, asked: 0))
        // he may still be at it, or it is about to come
        #expect(!Self.isMissing(500, 200, word: nil, asked: 0))
        // it came
        #expect(!Self.isMissing(1_000, 650, word: 300, asked: 0))
        // what stands there was said before it
        #expect(Self.isMissing(1_000, 650, word: 2_400, asked: 0))
    }

    @Test func aKnockIsNoWordAndANoisyRoomIsLeftAlone() {
        #expect(!Self.isMissing(760, 660, word: nil, asked: 0))
        #expect(!Self.isMissing(1_000, 650, word: nil, asked: 5))
    }
}
