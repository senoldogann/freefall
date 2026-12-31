import Testing
@testable import Reflex

@Suite("Listening on after an answer")
struct FollowUpTests {
    private static let usual = FollowUp(isWanted: true, wasSpoken: true, count: 1, inVain: 0, hasJob: false, isLocked: false, isJudgeThere: true, isOtherSoundPlaying: false)

    @Test func onlyWhoeverIsInATalkIsHeardWithoutACall() {
        #expect(Self.usual.isDue)
        let changes: [WritableKeyPath<FollowUp, Bool>] = [\.isWanted, \.wasSpoken, \.hasJob, \.isLocked, \.isJudgeThere, \.isOtherSoundPlaying]
        for change in changes {
            var other = Self.usual
            other[keyPath: change].toggle()
            #expect(!other.isDue, "\(other)")
        }
        var last = Self.usual
        last.count = 20
        #expect(!last.isDue)
    }

    @Test func whatCameToNothingMayBeSaidInOtherWordsButATelevisionIsNotHeardForEver() {
        var other = Self.usual
        other.inVain = 2
        #expect(other.isDue)
        other.inVain = 3
        #expect(!other.isDue)
    }

    @Test(arguments: [Order.agenda(day: .distantPast), .alarms, .person("annem"), .near("eczane"), .copy("a"), .timer(seconds: 60)])
    func whatIsPrivateIsNotToldForWordsThatMayBeForSomebodyElse(order: Order) {
        #expect(!order.needsNoCall)
        #expect(Order.answer("4").needsNoCall && Order.weather(day: .distantPast, place: nil).needsNoCall)
    }

    @Test func aVideoAJobTheLockOrTheSwitchEndsItAtOnceAndABrokenLineDoesNot() {
        for change in [\FollowUp.hasJob, \.isLocked, \.isOtherSoundPlaying, \.isWanted] {
            var other = Self.usual
            other[keyPath: change].toggle()
            #expect(!other.mayStay)
        }
        var alone = Self.usual
        alone.isJudgeThere = false
        #expect(alone.mayStay && !alone.isDue)
    }

    @Test func heHasHalfAMinuteAndWhatOthersSayDoesNotMakeItLonger() {
        #expect(FollowUp.patience == .seconds(30))
        #expect(FollowUp.left(after: .seconds(11), said: "anne telefonumu gördün mü") == .seconds(19))
        #expect(FollowUp.left(after: .seconds(29), said: "anne telefonumu gördün mü") == nil)
        // that may have been his call, and then he speaks now
        #expect(FollowUp.left(after: .seconds(29), said: "heyecan") == .seconds(8))
        #expect(FollowUp.left(after: .seconds(4), said: "heyecan") == .seconds(26))
    }

    @Test func aPressRightAfterTheFirstWordIsHisCall() {
        #expect(FollowUp.isCall("Hey ajan", after: .milliseconds(900)) && FollowUp.isCall("", after: .milliseconds(200)))
        #expect(!FollowUp.isCall("Hey ajan", after: .seconds(2)) && !FollowUp.isCall("Yarın sabah yediye", after: .milliseconds(900)))
    }

    @Test func aFewWordsMayHaveBeenHisCall() {
        #expect(["heyecan", "ajan", "ajan bir baksana"].allSatisfy(FollowUp.mayBeCall))
        #expect(!FollowUp.mayBeCall("") && !FollowUp.mayBeCall("anne telefonumu gördün mü"))
    }

    @Test(arguments: ["Tamam", "Teşekkürler.", "Tamam, teşekkür ederim!", "Yok sağ ol", "HAYIR", "Bu kadar", "gerek yok", "Artık dinleme", "Mikrofonu kapat.", "Dur"])
    func thanksEndTheTalk(said: String) { #expect(FollowUp.isFarewell(said)) }

    @Test(arguments: ["", "Tamam, ışığı da aç", "Yok, yarına kur", "Bu şarkıyı aç", "Teşekkür notu yaz", "saat kaç", "Dinlemeyi bıraktığım kitabı aç", "Spotify'ı kapat"])
    func aRequestIsNoFarewell(said: String) { #expect(!FollowUp.isFarewell(said)) }
}
