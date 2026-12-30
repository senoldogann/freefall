import Looks
import Testing

@testable import Freefall

@Suite("What is said of the steps")
struct NarrationTests {
    private var narration = Narration()

    @Test("two steps in half a second are said one after the other, never at once")
    mutating func two() {
        #expect(narration.step("WhatsApp açılıyor", in: .working, isAnotherSaid: false) == "WhatsApp açılıyor")
        #expect(narration.step("Ayşe aranıyor", in: .working, isAnotherSaid: false) == nil)
        #expect(narration.said(in: .working, isAnotherSaid: false) == "Ayşe aranıyor")
        #expect(narration.said(in: .working, isAnotherSaid: false) == nil)
    }

    @Test("of those that came meanwhile only the newest is said")
    mutating func newest() {
        _ = narration.step("bir", in: .working, isAnotherSaid: false)
        _ = narration.step("iki", in: .working, isAnotherSaid: false)
        _ = narration.step("üç", in: .working, isAnotherSaid: false)
        #expect(narration.said(in: .working, isAnotherSaid: false) == "üç")
        #expect(narration.said(in: .working, isAnotherSaid: false) == nil)
    }

    @Test("a step while an answer or a question is being said is dropped, not said later")
    mutating func during() {
        #expect(narration.step("Mesajlar açılıyor", in: .working, isAnotherSaid: true) == nil)
        #expect(narration.said(in: .working, isAnotherSaid: false) == nil)
    }

    @Test("nothing is said once the work is over", arguments: [Phase.landed, .failed, .asking, .listening, .idle])
    mutating func after(phase: Phase) {
        #expect(narration.step("geç kalan", in: phase, isAnotherSaid: false) == nil)
        _ = narration.step("bir", in: .working, isAnotherSaid: false)
        _ = narration.step("iki", in: .working, isAnotherSaid: false)
        #expect(narration.said(in: phase, isAnotherSaid: false) == nil)
    }

    @Test("the same step is not said twice, and one that came in between is then out of date")
    mutating func same() {
        _ = narration.step("aranıyor", in: .working, isAnotherSaid: false)
        _ = narration.step("yazılıyor", in: .working, isAnotherSaid: false)
        #expect(narration.step("aranıyor", in: .working, isAnotherSaid: false) == nil)
        #expect(narration.said(in: .working, isAnotherSaid: false) == nil)
    }

    @Test("the next request says it again")
    mutating func again() {
        _ = narration.step("aranıyor", in: .working, isAnotherSaid: false)
        _ = narration.said(in: .landed, isAnotherSaid: true)
        narration.begin()
        #expect(narration.step("aranıyor", in: .working, isAnotherSaid: false) == "aranıyor")
    }
}
