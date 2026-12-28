import Testing
@testable import Reflex

@Test func aPressBeginsToListenAndTheNextOneEndsTheSentence() {
    #expect(Press.meaning(isListening: false, hasWords: false, after: .seconds(60)) == .begin)
    #expect(Press.meaning(isListening: true, hasWords: true, after: .milliseconds(900)) == .end)
    #expect(Press.meaning(isListening: true, hasWords: true, after: .seconds(4)) == .end)
    // whoever has said nothing yet is in doubt whether it listens: the microphone must not close on him
    #expect(Press.meaning(isListening: true, hasWords: false, after: .seconds(3)) == .begin)
}

@Test func onePressThatComesTwiceDoesNotEndWhatItBegan() {
    #expect(Press.meaning(isListening: true, hasWords: false, after: .milliseconds(80)) == .nothing)
    #expect(Press.meaning(isListening: true, hasWords: false, after: .milliseconds(700)) == .nothing)
}

@Test func aPressThatIsLateForTheEndDoesNotCancelTheRequest() {
    #expect(Press.meaning(isListening: false, hasWords: true, after: .milliseconds(400)) == .nothing)
    // later it means that something new is to be said
    #expect(Press.meaning(isListening: false, hasWords: true, after: .milliseconds(1_500)) == .begin)
    // and where nothing was heard, the owner tries again at once
    #expect(Press.meaning(isListening: false, hasWords: false, after: .milliseconds(300)) == .begin)
}
