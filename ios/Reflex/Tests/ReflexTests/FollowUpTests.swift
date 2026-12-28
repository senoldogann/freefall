import Testing
@testable import Reflex

@Suite("Listening on after an answer")
struct FollowUpTests {
    private static let usual = FollowUp(isWanted: true, wasSpoken: true, count: 1, wasInVain: false, hasJob: false, isLocked: false, isJudgeThere: true, isOtherSoundPlaying: false)

    @Test func onlyWhoeverIsInATalkIsHeardWithoutACall() {
        #expect(Self.usual.isDue)
        let changes: [WritableKeyPath<FollowUp, Bool>] = [\.isWanted, \.wasSpoken, \.wasInVain, \.hasJob, \.isLocked, \.isJudgeThere, \.isOtherSoundPlaying]
        for change in changes {
            var other = Self.usual
            other[keyPath: change].toggle()
            #expect(!other.isDue, "\(other)")
        }
        var last = Self.usual
        last.count = 5
        #expect(!last.isDue)
        // whoever called and was not understood may say it in other words
        #expect(FollowUp(isWanted: true, wasSpoken: true, count: 0, wasInVain: true, hasJob: false, isLocked: false, isJudgeThere: true, isOtherSoundPlaying: false).isDue)
    }

    @Test func aPressRightAfterTheFirstWordIsHisCall() {
        #expect(FollowUp.isCall("Hey ajan", after: .milliseconds(900)) && FollowUp.isCall("", after: .milliseconds(200)))
        #expect(!FollowUp.isCall("Hey ajan", after: .seconds(2)) && !FollowUp.isCall("Yarın sabah yediye", after: .milliseconds(900)))
    }

    @Test func aFewWordsMayHaveBeenHisCall() {
        #expect(["heyecan", "ajan", "ajan bir baksana"].allSatisfy(FollowUp.mayBeCall))
        #expect(!FollowUp.mayBeCall("") && !FollowUp.mayBeCall("anne telefonumu gördün mü"))
    }

    @Test(arguments: ["Tamam", "Teşekkürler.", "Tamam, teşekkür ederim!", "Yok sağ ol", "HAYIR", "Bu kadar", "gerek yok"])
    func thanksEndTheTalk(said: String) { #expect(FollowUp.isFarewell(said)) }

    @Test(arguments: ["", "Tamam, ışığı da aç", "Yok, yarına kur", "Bu şarkıyı aç", "Teşekkür notu yaz", "saat kaç"])
    func aRequestIsNoFarewell(said: String) { #expect(!FollowUp.isFarewell(said)) }
}
