import Foundation
import Testing

@testable import Reflex

/// "ev konumumu unut": where he lives or works is forgotten without a model, and nothing that only sounds like it is.
@Suite("Forgetting a place")
struct ForgettingTests {
    @Test(arguments: [
        ("ev konumumu unut", "forget home"), ("Ev konumunu unut.", "forget home"), ("evimin konumunu unut", "forget home"), ("evin konumunu siler misin", "forget home"),
        ("lütfen ev adresimi unut", "forget home"), ("kayıtlı ev konumumu sil", "forget home"), ("artık evimin yerini unut", "forget home"), ("evimin nerede olduğunu unutur musun", "forget home"),
        ("nerede oturduğumu unut", "forget home"), ("nerede yaşadığımı unutsana", "forget home"), ("oturduğum yeri unut", "forget home"), ("benim ev konumumu kaldır", "forget home"),
        ("iş konumumu unut", "forget work"), ("işimin konumunu sil", "forget work"), ("iş yerimin adresini unut", "forget work"), ("iş yerimi unut", "forget work"),
        ("ofisin konumunu unut", "forget work"), ("nerede çalıştığımı unut", "forget work"), ("çalıştığım yeri unutabilir misin", "forget work"),
    ])
    func turkish(sentence: String, expected: String) {
        #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
    }

    @Test(arguments: [
        "evi unuttum", "evi unut", "ev konumumu unutma", "ev konumumu unuttun mu", "ev konumumu unutur", "evde telefonu unuttum", "ev adresimi Ali'ye gönder",
        "notlardaki ev adresimi sil", "ev konumumu sil diye Ali'ye yaz", "haritada ev konumumu sil", "konumumu unut", "ev alarmını sil", "iş toplantısını sil",
        "nerede oturduğumu biliyor musun", "eve varınca bunu unut", "bunu unut", "ev konumumu kaydet",
    ])
    func soundsLikeItInTurkish(sentence: String) {
        let order = Reflex(calendar: calendar).order(for: sentence, now: noon)
        if case .forgetPlace = order { Issue.record("\(sentence) was taken as \(short(order))") }
    }

    @Test(arguments: [
        ("forget where I live", "forget home"), ("Forget where my home is.", "forget home"), ("delete my home location", "forget home"), ("please remove the saved home address", "forget home"),
        ("can you forget my house location", "forget home"), ("erase the location of my home", "forget home"), ("forget my home address now", "forget home"),
        ("forget where I work", "forget work"), ("delete my saved work location", "forget work"), ("clear my office address", "forget work"), ("forget where my office is", "forget work"),
    ])
    func english(sentence: String, expected: String) {
        #expect(short(EnglishReflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
    }

    @Test(arguments: [
        "forget my home address in the note", "I forgot where I live", "don't forget where I live", "forget home", "delete home", "forget it", "forget about work",
        "do you know where I live", "forget where I live and order a pizza", "remove the home location from the map", "delete my work email address", "forget where I parked",
        "send my home location to Tom", "delete the home screen", "forget where Tom lives",
    ])
    func soundsLikeItInEnglish(sentence: String) {
        let order = EnglishReflex(calendar: calendar).order(for: sentence, now: noon)
        if case .forgetPlace = order { Issue.record("\(sentence) was taken as \(short(order))") }
    }

    @Test("it takes something away, so it is neither done for a locked phone nor taken as changing nothing")
    func takesAway() {
        #expect(!Order.forgetPlace("home").isHarmless)
        #expect(!Order.forgetPlace("home").changesNothing)
    }
}
