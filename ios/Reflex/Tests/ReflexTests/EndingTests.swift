import Testing
@testable import Reflex

/// Times in milliseconds.
private func isOver(clear: Bool, word: Int, voice: Int, quiet: Bool) -> Bool {
    Ending(isEmpty: false, isClear: clear, sinceWord: .milliseconds(word), sinceVoice: .milliseconds(voice), isQuiet: quiet, patience: Ending.patience).isOver
}

@Test func aRequestThatIsClearEndsWithTheVoice() {
    #expect(isOver(clear: true, word: 250, voice: 410, quiet: true))
    #expect(!isOver(clear: true, word: 250, voice: 390, quiet: true))
    // the last word may still change
    #expect(!isOver(clear: true, word: 100, voice: 450, quiet: true))
    // what is not clear gets more time
    #expect(!isOver(clear: false, word: 600, voice: 800, quiet: true))
    #expect(isOver(clear: false, word: 1_010, voice: 1_200, quiet: true))
}

@Test func whoeverIsStillSpeakingIsNotInterrupted() {
    // "yarın hava nasıl" makes sense, "olursa olsun" is being said, and between two syllables it is quiet
    #expect(!isOver(clear: true, word: 480, voice: 60, quiet: true))
    #expect(!isOver(clear: true, word: 900, voice: 30, quiet: false))
}

@Test func aSentenceEndsWhereItIsNeverQuiet() {
    for clear in [true, false] {
        #expect(!isOver(clear: clear, word: 1_900, voice: 0, quiet: false))
        #expect(isOver(clear: clear, word: 2_010, voice: 0, quiet: false))
    }
}

@Test func whoeverSaysNothingIsWaitedFor() {
    let silent = { (time: Duration, patience: Duration) in Ending(isEmpty: true, isClear: false, sinceWord: time, sinceVoice: time, isQuiet: true, patience: patience).isOver }
    #expect(!silent(.seconds(7), Ending.patience) && silent(.seconds(9), Ending.patience))
    // whoever was not called again waits for less
    #expect(!silent(.seconds(4), FollowUp.patience) && silent(.seconds(6), FollowUp.patience))
    // his voice is there and the first word not yet; but a room that is never quiet ends it, too
    let begun = { (time: Duration) in Ending(isEmpty: true, isClear: false, sinceWord: time, sinceVoice: .milliseconds(100), isQuiet: false, patience: FollowUp.patience).isOver }
    #expect(!begun(.milliseconds(5_300)) && begun(.milliseconds(7_100)))
}
