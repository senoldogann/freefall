import Testing
@testable import Reflex

struct HearingTests {
    private func piece(_ hearing: Hearing, isLoud: Bool) -> Hearing { hearing.with(milliseconds: 100, isLoud: isLoud, given: 1, isLost: false) }

    @Test func aRoomWithoutAVoiceIsNotLoud() {
        // the tap of the phone itself is as loud as a voice and comes first
        let hearing = (0..<20).reduce(Hearing.silence) { piece($0, isLoud: $1 < 3) }
        #expect(hearing == Hearing(listened: 2_000, loud: 0, given: 20, lost: 0, answers: 0))
    }

    @Test func aVoiceThatNobodyUnderstoodIsSeen() {
        let hearing = (0..<20).reduce(Hearing.silence) { piece($0, isLoud: $1 >= 8 && $1 < 15) }
        #expect(hearing.note == "listened=2000 loud=700 given=20 lost=0 answers=0")
    }

    @Test func whatNeverReachedTheRecognizerIsCounted() {
        let hearing = (0..<3).reduce(Hearing.silence) { sum, _ in sum.with(milliseconds: 100, isLoud: false, given: 0, isLost: true) }.withAnswer()
        #expect(hearing == Hearing(listened: 300, loud: 0, given: 0, lost: 3, answers: 1))
    }
}
