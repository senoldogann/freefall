import Testing
@testable import Reflex

@Suite("Listening on after an answer")
struct FollowUpTests {
    private static let usual = FollowUp(wasSpoken: true, wasInVain: false, hasJob: false, isLocked: false, isOtherSoundPlaying: false)

    @Test func onlyWhoeverIsInATalkIsHeardWithoutACall() {
        #expect(Self.usual.isDue)
        let changes: [WritableKeyPath<FollowUp, Bool>] = [\.wasSpoken, \.wasInVain, \.hasJob, \.isLocked, \.isOtherSoundPlaying]
        for change in changes {
            var other = Self.usual
            other[keyPath: change].toggle()
            #expect(!other.isDue, "\(other)")
        }
    }

    @Test(arguments: ["Tamam", "Teşekkürler.", "Tamam, teşekkür ederim!", "Yok sağ ol", "HAYIR", "Bu kadar", "gerek yok"])
    func thanksEndTheTalk(said: String) { #expect(FollowUp.isFarewell(said)) }

    @Test(arguments: ["", "Tamam, ışığı da aç", "Yok, yarına kur", "Bu şarkıyı aç", "Teşekkür notu yaz", "saat kaç"])
    func aRequestIsNoFarewell(said: String) { #expect(!FollowUp.isFarewell(said)) }
}
