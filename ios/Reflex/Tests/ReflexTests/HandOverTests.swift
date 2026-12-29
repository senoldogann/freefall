import Testing
@testable import Reflex

/// Times in milliseconds from the hand-over.
private func handOver(voice: [(Int, Int)], word: Int?, next: Int? = nil) -> HandOver {
    HandOver(voice: voice.map { (from: $0.0, to: $0.1) }, lastWord: word, nextVoice: next)
}

@Test func voiceAfterTheLastWordIsCounted() {
    // he held the turn with a sound the words never took up
    #expect(handOver(voice: [(-900, -100)], word: -1_000).voiced == 800)
    // voice the words did take up is not counted again
    #expect(handOver(voice: [(-900, -100)], word: -300).voiced == 200)
    // no word ever: the last two seconds, no more
    #expect(handOver(voice: [(-3_000, -500)], word: nil).voiced == 1_500)
    // stretches that overlap are not counted twice, and order does not matter
    #expect(handOver(voice: [(-400, -100), (-600, -300)], word: -1_000).voiced == 500)
    // silence after the last word counts nothing
    #expect(handOver(voice: [(-900, -600)], word: -500).voiced == 0)
}

@Test func theTrailIsSigned() {
    // voice ran on past the words
    #expect(handOver(voice: [(-900, -100)], word: -500).trail == 400)
    // the words lagged behind the voice, as they ordinarily do
    #expect(handOver(voice: [(-900, -600)], word: -400).trail == -200)
    // at the same moment is zero, and is a number
    #expect(handOver(voice: [(-900, -400)], word: -400).trail == 0)
    // nothing heard, or no word: no number
    #expect(handOver(voice: [], word: -400).trail == nil)
    #expect(handOver(voice: [(-900, -400)], word: nil).trail == nil)
}

@Test func aVoiceAgainCountsOnlyWhileItIsSoon() {
    #expect(handOver(voice: [], word: nil, next: 0).again == 0)
    #expect(handOver(voice: [], word: nil, next: 2_999).again == 2_999)
    #expect(handOver(voice: [], word: nil, next: 3_000).again == nil)
    // not heard at all is not the same as heard late, and neither is a number
    #expect(handOver(voice: [], word: nil).again == nil)
}
