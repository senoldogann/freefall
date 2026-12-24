import Foundation
import Testing

@testable import Reflex

private let calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
    calendar.locale = Locale(identifier: "tr_TR")
    calendar.firstWeekday = 2
    return calendar
}()

private let format = {
    let format = DateFormatter()
    format.calendar = calendar
    format.timeZone = calendar.timeZone
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "yyyy-MM-dd HH:mm"
    return format
}()

/// One line per order, so that the tables below can be read.
private func short(_ order: Order?) -> String {
    switch order {
    case nil: "-"
    case let .alarm(alarm): "alarm \(format.string(from: alarm.at))\(alarm.days.isEmpty ? "" : " days \(alarm.days.sorted())")\(alarm.label.isEmpty ? "" : " \(alarm.label)")"
    case let .timer(seconds): "timer \(seconds)"
    case let .reminder(title, at, _): "remind \(title)\(at.map { " \(format.string(from: $0))" } ?? "")"
    case let .event(title, start, _, _): "event \(title) \(format.string(from: start))"
    case let .agenda(day): "agenda \(format.string(from: day).prefix(10))"
    case let .weather(day, place): "weather \(format.string(from: day).prefix(10))\(place.map { " \($0)" } ?? "")"
    case let .fact(fact): "fact \(fact.rawValue)"
    case .undo: "undo"
    }
}

/// Thursday night.
private let night = format.date(from: "2026-12-24 23:40")!
private let noon = format.date(from: "2026-12-24 13:10")!

@Test(arguments: [
    ("Yarın sabah yediye alarm kur", "alarm 2026-12-25 07:00"),
    ("yarın sabah 7'ye alarm kur", "alarm 2026-12-25 07:00"),
    ("Yarın 07.30'a alarm kurar mısın", "alarm 2026-12-25 07:30"),
    ("Beni altı buçukta uyandır", "alarm 2026-12-25 06:30"),
    ("Beni yarın sekize çeyrek kala uyandır lütfen", "alarm 2026-12-25 07:45"),
    ("Yediyi yirmi geçeye alarm kur", "-"),
    ("Yediyi yirmi geçe alarm kur", "alarm 2026-12-25 07:20"),
    ("Yarım saat sonra beni uyandır", "alarm 2026-12-25 00:10"),
    ("Her sabah yedide alarm kur", "alarm 2026-12-25 07:00 days [1, 2, 3, 4, 5, 6, 7]"),
    ("Hafta içi her gün 6.45'e alarm kur", "alarm 2026-12-25 06:45 days [2, 3, 4, 5, 6]"),
    ("Cumartesi günü saat 10'a alarm kur", "alarm 2026-12-26 10:00"),
    ("Yarın yediye okul için alarm kur", "alarm 2026-12-25 07:00 Okul"),
    ("Yarın için yedide alarm kur", "alarm 2026-12-25 07:00"),
    ("alarm kur 7ye", "alarm 2026-12-25 07:00"),
    ("Salı günleri 17.15'e alarm ayarla", "alarm 2026-12-29 17:15 days [3]"),
    ("ee bana 5'e bi alarm koyar mısın", "alarm 2026-12-25 05:00"),
    ("20 dakika sonraya alarm kur", "alarm 2026-12-25 00:00"),
    ("On dakikalık zamanlayıcı başlat", "timer 600"),
    ("10 dakikalık bir zamanlayıcı kur", "timer 600"),
    ("Bir saat yirmi dakikalık sayaç başlat", "timer 4800"),
    ("Zamanlayıcıyı 5 dakikaya ayarla", "timer 300"),
    ("Bir buçuk saatlik zamanlayıcı kur", "timer 5400"),
    ("Üç dakika say", "timer 180"),
    ("Akşam sekizde çöpü çıkarmayı hatırlat", "remind Çöpü çıkar 2026-12-25 20:00"),
    ("Süt almayı hatırlat", "remind Süt al"),
    ("Yarın bankaya gitmeyi hatırlat bana", "remind Bankaya git 2026-12-25 09:00"),
    ("Pazartesi on birde bankaya gitmeyi hatırlat", "remind Bankaya git 2026-12-28 11:00"),
    ("45 dakika sonra fırını kapatmamı hatırlat", "remind Fırını kapat 2026-12-25 00:25"),
    ("Yarın akşam ilacımı içmeyi hatırlat", "remind İlacımı iç 2026-12-25 19:00"),
    ("Yarın saat üçte dişçi randevusu ekle takvime", "event Dişçi randevusu 2026-12-25 15:00"),
    ("Cuma günü saat 14'te Ayşe ile toplantı var, ekle", "event Ayşe ile toplantı 2026-12-25 14:00"),
    ("Haftaya salı sabah dokuz buçukta doktor randevusu ekle", "event Doktor randevusu 2026-12-29 09:30"),
    ("31 Aralık saat 23.00'te annemi aramayı takvime ekle", "event Annemi ara 2026-12-31 23:00"),
    ("Yarın takvimimde ne var", "agenda 2026-12-25"),
    ("Bugün programım ne", "agenda 2026-12-24"),
    ("Yarın hava nasıl olacak", "weather 2026-12-25"),
    ("Hava nasıl", "weather 2026-12-24"),
    ("Ankara'da yarın hava nasıl", "weather 2026-12-25 Ankara"),
    ("Yarın yağmur yağacak mı", "weather 2026-12-25"),
    ("Saat kaç", "fact time"),
    ("Pilim yüzde kaç", "fact battery"),
    ("iOS sürümünü söyle", "fact version"),
    ("Telefonda ne kadar boş yer kaldı", "fact storage"),
    ("Bugün günlerden ne", "fact date"),
    ("Bugün ayın kaçı", "fact date"),
    ("Geri al", "undo"),
])
func understands(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: night)) == expected)
}

@Test(arguments: [
    ("Altıya alarm kur", "alarm 2026-12-24 18:00"),
    ("Akşam sekizde çöpü çıkarmayı hatırlat", "remind Çöpü çıkar 2026-12-24 20:00"),
    ("Bu akşam yedide Ali ile yemek var takvime ekle", "event Ali ile yemek 2026-12-24 19:00"),
    ("Öğleden sonra dörtte toplantı ekle", "event Toplantı 2026-12-24 16:00"),
    ("Hafta içi her gün 06.45'e alarm kur", "alarm 2026-12-25 06:45 days [2, 3, 4, 5, 6]"),
    ("Saat 8 buçukta beni uyandır", "alarm 2026-12-25 08:30"),
    ("Akşam 9'da ilaç içmeyi takvime ekle", "event İlaç iç 2026-12-24 21:00"),
    ("Gece on ikide ilaç almayı hatırlat", "remind İlaç al 2026-12-25 00:00"),
    ("Bugün öğlen 1'de Zeynep ile buluşma ekle", "-"),
])
func knowsWhatIsStillToCome(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Whoever is not sure of every word has to leave it to somebody who is.
@Test(arguments: [
    "Yediye, yok sekize alarm kur", "Alarmı kurma", "Yarın yediye alarm kur ve Ali'ye yaz", "Yarın yediye alarm kur ve yaz", "Alarm kur", "Yedideki alarmı sil",
    "Ali'ye geç kalacağım yaz", "Annemi ara", "WhatsApp'ı aç", "Wi-Fi'ı kapat", "Saat kaçta kalkmam lazım", "Listeye süt ekle",
    "Hava durumunu Ali'ye yaz", "Bana bir hikaye anlat", "Yarın dokuzda bankaya gitmem gerektiğini hatırlat", "Pilimi neden bu kadar çabuk bitiyor",
    "Takvimimdeki toplantıyı sil", "Yarın saat üçte ne yapıyorum", "İki saat sonra hava nasıl olacak", "Saat 25'e alarm kur", "",
    "Son gelen mesajı oku", "Yarınki toplantıyı saat dörde al", "Toplantıyı iptal et", "Her gün yedide çöpü çıkarmayı hatırlat",
    "annem hep yarın şemsiye almayı hatırlatır bana", "eve varınca çiçekleri sulamamı hatırlat", "Ali'ye yarın toplantıyı hatırlat diye mesaj at",
    "ocağın 3'ünde sabah 10'da sigortayı yenilememi hatırlat", "her ayın 1inde aidatı yatırmamı hatırlat", "Mehmet beni arayınca borcunu sormamı hatırlat",
    "her iki saatte bir su içmemi hatırlat", "takvimime salı 10'da sunum diye bir şey ekle", "ayın 29'unda saat 2'de noterde işim var takvime kaydet",
    "bugün saat beşte annemi arayacağım takvime ekle", "Cuma günü 7'ye veli toplantısı yaz", "perşembe öğleden sonra ikiye veli toplantısı ekler misin", "akşama babamı aramayı hatırlat",
])
func leavesAloneWhatItDoesNotKnow(sentence: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: night)) == "-")
}

/// The same lines as in the Mac's tests.
@Test(arguments: [
    (#"{"kind":"alarm","at":"2026-12-25T07:00:00","days":[],"text":""}"#, "alarm 2026-12-25 07:00"),
    (#"{"kind":"alarm","at":"2026-12-25T06:45:00","days":[1,2,3,4,5],"text":"İş"}"#, "alarm 2026-12-25 06:45 days [2, 3, 4, 5, 6] İş"),
    (#"{"kind":"timer","seconds":600}"#, "timer 600"),
    (#"{"kind":"remind","text":"Süt al","at":null,"days":[]}"#, "remind Süt al"),
    (#"{"kind":"event","text":"Dişçi","at":"2026-12-25T15:00:00","end":"2026-12-25T15:30:00","days":[]}"#, "event Dişçi 2026-12-25 15:00"),
    (#"{"kind":"agenda","day":"2026-12-25"}"#, "agenda 2026-12-25"),
    (#"{"kind":"weather","day":"2026-12-24","place":"Ankara"}"#, "weather 2026-12-24 Ankara"),
    (#"{"kind":"alarm","days":[],"text":""}"#, "-"),
])
func readsWhatTheMacWrites(line: String, expected: String) throws {
    #expect(short(try JSONDecoder().decode(WireOrder.self, from: Data(line.utf8)).order(in: calendar)) == expected)
}

/// It runs on every word somebody says, on the main thread.
@Test func isQuick() {
    let reflex = Reflex(calendar: calendar)
    let clock = ContinuousClock()
    let time = clock.measure { for _ in 0..<1000 { _ = reflex.order(for: "Yarın sabah yedi buçukta dişçi randevusu ekle takvime", now: night) } }
    #expect(time / 1000 < .milliseconds(1))
}
