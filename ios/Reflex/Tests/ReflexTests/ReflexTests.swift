import Foundation
import Testing

@testable import Reflex

let calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
    calendar.locale = Locale(identifier: "tr_TR")
    calendar.firstWeekday = 2
    return calendar
}()

let format = {
    let format = DateFormatter()
    format.calendar = calendar
    format.timeZone = calendar.timeZone
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "yyyy-MM-dd HH:mm"
    return format
}()

/// One line per order, so that the tables below can be read.
func short(_ order: Order?) -> String {
    switch order {
    case nil: "-"
    case let .alarm(alarm): "alarm \(format.string(from: alarm.at))\(alarm.days.isEmpty ? "" : " days \(alarm.days.sorted())")\(alarm.label.isEmpty ? "" : " \(alarm.label)")"
    case let .timer(seconds): "timer \(seconds)"
    case let .reminder(title, at, _): "remind \(title)\(at.map { " \(format.string(from: $0))" } ?? "")"
    case let .event(title, start, _, _): "event \(title) \(format.string(from: start))"
    case let .agenda(day): "agenda \(format.string(from: day).prefix(10))"
    case let .weather(day, place): "weather \(format.string(from: day).prefix(10))\(place.map { " \($0)" } ?? "")"
    case let .near(word): "near \(word)"
    case let .fact(fact): "fact \(fact.rawValue)"
    case let .answer(answer): answer
    case let .exchange(exchange): "\(exchange.amount) \(exchange.from.rawValue) \(exchange.into.rawValue)"
    case .chance(.coin): "coin"
    case .chance(.dice): "dice"
    case let .chance(.number(range)): "any of \(range)"
    case .loudness(.up): "louder"
    case .loudness(.down): "less loud"
    case let .loudness(.percent(percent)): "loud \(percent)"
    case let .visit(links, app): "visit \(app) \(links.joined(separator: " "))"
    case let .copy(text): "copy \(text)"
    case let .person(name): "person \(name)"
    case let .here(place): "here \(place)"
    case let .watch(place): "watch \(place)"
    case let .forgetPlace(place): "forget \(place)"
    case .undo: "undo"
    case .alarms: "alarms"
    case .silence(.everyAlarm): "silence all"
    case .silence(.timers): "silence timers"
    case .silence(.alarm(nil)): "silence the only one"
    case let .silence(.named(name)): "silence \(name)"
    case let .silence(.alarm(time?)):
        String(format: "silence %02d:%02d", time.hour, time.minute) + (time.isOpen ? "?" : "") + (time.day.map { " \(format.string(from: $0).prefix(10))" } ?? "")
    }
}

/// Thursday night.
private let night = format.date(from: "2026-12-24 23:40")!
let noon = format.date(from: "2026-12-24 13:10")!

@Test(arguments: [
    ("Yarın sabah yediye alarm kur", "alarm 2026-12-25 07:00"),
    ("yarın sabah 7'ye alarm kur", "alarm 2026-12-25 07:00"),
    ("Yarın 07.30'a alarm kurar mısın", "alarm 2026-12-25 07:30"),
    ("Beni altı buçukta uyandır", "alarm 2026-12-25 06:30"),
    ("Beni yarın sekize çeyrek kala uyandır lütfen", "alarm 2026-12-25 07:45"),
    ("Bire çeyrek kala alarm kur", "alarm 2026-12-25 00:45"),
    ("Yarın bire çeyrek kala alarm kur", "alarm 2026-12-25 12:45"),
    ("Öğlen bire çeyrek kala alarm kur", "alarm 2026-12-25 12:45"),
    ("Gece bire çeyrek kala alarm kur", "alarm 2026-12-25 00:45"),
    ("Sabah bire çeyrek kala alarm kur", "alarm 2026-12-25 00:45"),
    ("Akşam 12'de alarm kur", "-"),
    ("Yarın akşam 12'de alarm kur", "-"),
    ("Gece 12'de alarm kur", "alarm 2026-12-25 00:00"),
    ("Akşam 11'de alarm kur", "alarm 2026-12-25 23:00"),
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
    ("999999999999999999 dakikalık zamanlayıcı kur", "-"),
    ("9223372036854775807 saniyelik zamanlayıcı kur", "-"),
    ("999999999999999999 dakika sonra alarm kur", "-"),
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
    ("Kral şu anda telefonun şarjı yüzde kaç", "fact battery"),
    ("Şarjım kaç dostum", "fact battery"),
    ("Sesi aç", "louder"),
    ("Telefonun sesini biraz açar mısın", "louder"),
    ("Sesi biraz kıs", "less loud"),
    ("Sesi kapat", "loud 0"),
    ("Sesi sonuna kadar aç", "loud 100"),
    ("Sesi yarıya indir", "loud 50"),
    ("Sesi yüzde 40 yap", "loud 40"),
    ("Sesi %40 yap", "loud 40"),
    ("Sesi yüzde kırk beşe getir", "loud 45"),
    ("Sesi yüzde yetmişe çıkar", "loud 70"),
    ("Sesi yüzde yüz yap", "loud 100"),
    ("Sesi yüzde yirmi artır", "-"),
    ("Sesi yüzde yirmiye artır", "loud 20"),
    ("Sesi yüzde otuza düşür", "loud 30"),
    ("Sesi %30'a yükselt", "loud 30"),
    ("Sesi %30 azalt", "-"),
    ("Sesi yüzde yirmi çıkar", "-"),
    ("Ses yüzde kaç", "fact loudness"),
    ("Sesi yüzde yüz elli yap", "-"),
    ("Sesi yüzde 140 yap", "-"),
    ("Sesi açma", "-"),
    ("Sesi aç mı", "-"),
    ("Sesi aç ve müziği durdur", "-"),
    ("Televizyonun sesini kıs", "-"),
    ("Sesli mesaj aç", "-"),
    ("Alarmın sesini kıs", "-"),
    ("Sesi kısık mı", "-"),
    ("iOS sürümünü söyle", "fact version"),
    ("Telefonda ne kadar boş yer kaldı", "fact storage"),
    ("Bugün günlerden ne", "fact date"),
    ("Bugün ayın kaçı", "fact date"),
    ("Geri al", "undo"),
    ("14:00 alarmını sil", "silence 14:00"),
    ("Yarın 14.00 alarmını iptal et", "silence 14:00 2026-12-25"),
    ("7 alarmını kapat", "silence 07:00?"),
    ("Yedideki alarmı sil", "silence 07:00?"),
    ("Saat 7'deki alarmı kaldır", "silence 07:00?"),
    ("Yedi buçuktaki alarmı siler misin", "silence 07:30?"),
    ("Akşam yedideki alarmı iptal eder misin", "silence 19:00"),
    ("Yarınki 7 alarmını sil", "silence 07:00? 2026-12-25"),
    ("Alarmı sil", "silence the only one"),
    ("Okul alarmını sil", "silence Okul"),
    ("yirmi üç alarmını sil", "silence 23:00"),
    ("Müsaitsem yarın yedide alarmı kur", "-"),
    ("Hatırlat süt almayı", "remind Süt al"),
    ("Hatırlat yarın süt almayı", "remind Süt al 2026-12-25 09:00"),
    ("Hatırlat Ali'ye süt almayı", "-"),
    ("Hatırlat Ali süt alsın", "-"),
    ("Her sabah her akşam yedide beni uyandır", "-"),
    ("Hafta içi her sabah yedide beni uyandır", "alarm 2026-12-25 07:00 days [2, 3, 4, 5, 6]"),
    ("Gelirsen yarın saat üçte toplantı ekle takvime", "-"),
    ("Hasan'ı aramayı yarın hatırlat", "remind Hasan'ı ara 2026-12-25 09:00"),
    ("Deneme toplantısı alarmını iptal et", "silence Deneme toplantısı"),
    ("Bütün alarmları sil", "silence all"),
    ("Tüm alarmlarımı iptal et", "silence all"),
    ("Alarmları kapat", "silence all"),
    ("Sayacı durdur", "-"),
    ("Zamanlayıcıyı iptal et", "-"),
    ("sayacı kapatsana", "-"),
    ("Hangi alarmlar kurulu", "alarms"),
    ("Alarmlarım neler", "alarms"),
    ("Kurulu alarmlarımı göster", "alarms"),
    ("Alarmım var mı", "alarms"),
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

/// The next one, as a clock on the wall would show it.
@Test(arguments: [("2026-12-25 00:10", "2026-12-25 00:45"), ("2026-12-25 10:00", "2026-12-25 12:45"), ("2026-12-25 13:10", "2026-12-26 00:45")])
func aQuarterToOneIsTheNextOne(now: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: "Bire çeyrek kala alarm kur", now: format.date(from: now)!)) == "alarm \(expected)")
}

/// Whoever is still up after midnight calls the day that has begun tomorrow. Until 2026-12-31 "yarın sekize alarm kur" at twenty to one was set for a day later, and nothing rang that morning.
@Test(arguments: [
    ("00:40", "Yarın sekize alarm kur", "alarm 2026-12-25 08:00"),
    ("03:50", "Yarın sabah yedi buçukta beni uyandır", "alarm 2026-12-25 07:30"),
    ("00:40", "Yarın 14'te dişçi randevusu ekle", "event Dişçi randevusu 2026-12-25 14:00"),
    ("00:40", "Bugün 14'te dişçi randevusu ekle", "event Dişçi randevusu 2026-12-25 14:00"),
    ("00:40", "Öbür gün 9'da ilaç almayı hatırlat", "remind İlaç al 2026-12-26 09:00"),
    // and whoever is up already means the next one
    ("04:10", "Yarın sekize alarm kur", "alarm 2026-12-26 08:00"),
    ("00:40", "Set an alarm for 8 tomorrow morning", "alarm 2026-12-25 08:00"),
    ("00:40", "Remind me to take my pills the day after tomorrow at 9 am", "remind Take my pills 2026-12-26 09:00"),
    ("04:10", "Set an alarm for 8 tomorrow morning", "alarm 2026-12-26 08:00"),
])
func tomorrowBeginsWithTheMorning(clock: String, sentence: String, expected: String) {
    let isEnglish = sentence.contains("tomorrow")
    let now = format.date(from: "2026-12-25 \(clock)")!
    #expect(short(isEnglish ? EnglishReflex(calendar: calendar).order(for: sentence, now: now) : Reflex(calendar: calendar).order(for: sentence, now: now)) == expected)
}

/// 29 February asked for after February of a leap year is left to the model, not moved to 1 March of the next year.
@Test func leavesALeapDayWithNoNextYearToTheModel() {
    let march = format.date(from: "2028-03-01 13:10")!
    #expect(short(Reflex(calendar: calendar).order(for: "29 Şubat sabah yediye alarm kur", now: march)) == "-")
    let january = format.date(from: "2028-01-15 13:10")!
    #expect(short(Reflex(calendar: calendar).order(for: "29 Şubat sabah yediye alarm kur", now: january)) == "alarm 2028-02-29 07:00")
}

/// A word for the part of the day after the clock names the title when it is right before it.
@Test(arguments: [
    ("yarın 13'te öğle randevusu ekle", "event Öğle randevusu 2026-12-25 13:00"),
    ("yarın 19'da akşam yemeği ekle takvime", "event Akşam yemeği 2026-12-25 19:00"),
    ("yarın 8'de sabah toplantısı ekle ajandaya", "event Sabah toplantısı 2026-12-25 08:00"),
    ("yarın öğlen 1'de öğle yemeği takvime ekle", "event Öğle yemeği 2026-12-25 13:00"),
    ("cuma akşam 8'de akşam yemeği ekle takvime", "event Akşam yemeği 2026-12-25 20:00"),
    ("yarın sabah 10'da toplantı kaydet", "event Toplantı 2026-12-25 10:00"),
    ("bu akşam 7'de Elifsu'yla yemek ekle takvime", "event Elifsu'yla yemek 2026-12-24 19:00"),
    ("pazartesi öğleden sonra 3'te görüşme takvime ekle", "event Görüşme 2026-12-28 15:00"),
    ("salı öğlen 12'de toplantı ekle takvime", "event Toplantı 2026-12-29 12:00"),
])
func keepsThePartOfDayNextToTheClockInTheTitle(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// A part word after a clock is time unless it makes a compound noun with the next word: "akşam toplantı" vs "akşam yemeği".
@Test(arguments: [
    ("saat 8'de akşam toplantı ekle", "event Toplantı 2026-12-24 20:00"),
    ("saat 7'de akşam yemeği ekle", "event Akşam yemeği 2026-12-24 19:00"),
    ("yarın saat 9'da sabah toplantısı ekle", "event Sabah toplantısı 2026-12-25 09:00"),
    ("yarın saat 8'de sabah dersi ekle", "event Sabah dersi 2026-12-25 08:00"),
    ("yarın saat 9'da sabah kahvaltı ekle takvime", "event Kahvaltı 2026-12-25 09:00"),
    ("yarın saat 12'de öğle yemeği ekle", "event Öğle yemeği 2026-12-25 12:00"),
    ("yarın saat 13'te öğle randevusu ekle", "event Öğle randevusu 2026-12-25 13:00"),
    ("yarın saat 4'te öğleden sonra görüşme ekle", "event Görüşme 2026-12-25 16:00"),
    ("yarın saat 9'da gece vardiyası ekle takvime", "event Gece vardiyası 2026-12-25 21:00"),
    ("yarın saat 10'da gece nöbeti ekle takvime", "event Gece nöbeti 2026-12-25 22:00"),
])
func treatsThePartOfDayAsTimeWhenItIsNotACompound(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// An appointment at six, seven or eight without sabah or akşam can be before work or after it, so the model decides.
@Test(arguments: [
    ("yarın 6'da koşu ekle takvime", "-"),
    ("yarın 7'de kahvaltı ekle takvime", "-"),
    ("yarın 8'de toplantı ekle takvime", "-"),
    ("yarın 8'de spor yapmayı hatırlat", "-"),
    ("yarın 06:30'da koşu ekle takvime", "event Koşu 2026-12-25 06:30"),
    ("yarın akşam 6'da antrenman ekle takvime", "event Antrenman 2026-12-25 18:00"),
    ("yarın sabah 6'da antrenman ekle takvime", "event Antrenman 2026-12-25 06:00"),
    ("yarın 2'de görüşme ekle takvime", "event Görüşme 2026-12-25 14:00"),
    ("yarın 5'te görüşme ekle takvime", "event Görüşme 2026-12-25 17:00"),
    ("yarın 9'da görüşme ekle takvime", "event Görüşme 2026-12-25 09:00"),
    ("yarın 18'de antrenman ekle takvime", "event Antrenman 2026-12-25 18:00"),
    ("yarın 6'da alarm kur", "alarm 2026-12-25 06:00"),
])
func leavesAnUnclearAppointmentHourToTheModel(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Everyday weather and phone facts, including fillers, corrections and the words people really use.
@Test(arguments: [
    ("akşam hava serin olur mu", "weather 2026-12-24"),
    ("bugün hava kapalı mı", "weather 2026-12-24"),
    ("yarın kar yağacak mı", "weather 2026-12-25"),
    ("yarın rüzgarlı mı olacak hava", "weather 2026-12-25"),
    ("dışarısı bugün sıcak mı", "weather 2026-12-24"),
    ("yarın dışarı çıkabilir miyim hava nasıl olacak", "weather 2026-12-25"),
    ("cumartesi denize girilir mi hava nasıl", "weather 2026-12-26"),
    ("yarın sabah hava soğuk mu olacak", "weather 2026-12-25"),
    ("bugün hava durumu nasıl peki", "weather 2026-12-24"),
    ("pardon yarın değil yarından sonra hava nasıl", "weather 2026-12-26"),
    ("yok yok İzmir'de değil Ankara'da hava nasıl", "weather 2026-12-24 Ankara"),
    ("ayın kaçındayız", "fact date"),
    ("bugün ne günü", "fact date"),
    ("bugünün tarihi ne", "fact date"),
    ("yani bugün hangi gün", "fact date"),
    ("hangi gündeyiz", "fact date"),
    ("hafızada ne kadar yer var", "fact storage"),
    ("kaç GB boş alanım var", "fact storage"),
    ("telefonda boş yer kaldı mı", "fact storage"),
    ("pardon saat kaç olmuş", "fact time"),
    ("ıı saat kaç oldu", "fact time"),
    ("saat kaçta kaldı", "fact time"),
    ("ses seviyem kaç", "fact loudness"),
    ("sürüm numarası nedir", "fact version"),
    ("şey hangi sürüm yüklü", "fact version"),
])
func understandsWeatherAndFacts(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Everyday alarms and reminders.
@Test(arguments: [
    ("ee cuma 13.30'a alarm", "alarm 2026-12-25 13:30"),
    ("her sabah 06.15 alarmı", "alarm 2026-12-25 06:15 days [1, 2, 3, 4, 5, 6, 7]"),
    ("yarın sabah 05:30 alarm", "alarm 2026-12-25 05:30"),
    ("yarın sabah 6:45'e bi alarm", "alarm 2026-12-25 06:45"),
    ("ıı yarın sabah yediye alarm", "alarm 2026-12-25 07:00"),
    ("sabah 8'e bir alarm koyar mısın", "alarm 2026-12-25 08:00"),
    ("sabah 7'ye bi alarm kur", "alarm 2026-12-25 07:00"),
    ("haftaya çarşamba sabah yedide beni uyandır", "alarm 2026-12-30 07:00"),
    ("yarın sabah 7'de beni uyandır", "alarm 2026-12-25 07:00"),
    ("pazartesi sabah 6'da beni kaldır", "alarm 2026-12-28 06:00"),
    ("pardon yarın değil cumartesi sabah 7'ye alarm kur", "alarm 2026-12-26 07:00"),
    ("yarın sabah 7'ye okul alarmı kur", "alarm 2026-12-25 07:00 Okul"),
    ("yarın sabah 7'ye iş alarmı kur", "alarm 2026-12-25 07:00 İş"),
    ("yarın sabah 7'ye spor alarmı kur", "alarm 2026-12-25 07:00 Spor"),
    ("cumartesi sabah 10'da kuaför randevusunu hatırlat", "remind Kuaför randevusu 2026-12-26 10:00"),
    ("pardon yarın değil bugün akşam ilaç almayı hatırlat", "remind İlaç al 2026-12-24 19:00"),
    ("saat 11'de Doruk'a dönmeyi hatırlat", "remind Doruk'a dön 2026-12-25 11:00"),
    ("ıı yarın saat 4'te Kerem'e kitabı vermeyi hatırlat", "remind Kerem'e kitabı ver 2026-12-25 16:00"),
    ("doktor randevusunu hatırlat", "remind Doktor randevusu"),
    ("kitabını hatırlat", "remind Kitabı"),
    ("yarın 9'da anneme gitmeyi hatırlat", "remind Anneme git 2026-12-25 09:00"),
])
func understandsAlarmsAndReminders(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Everyday events, agenda questions and alarm silencing.
@Test(arguments: [
    ("perşembe saat 15.30'da sunum kaydet takvime", "event Sunum 2026-12-24 15:30"),
    ("şey pazar 15'te doğum günü parti takvime ekle", "event Doğum günü parti 2026-12-27 15:00"),
    ("yarın 4'te doğum günü yemeği ekle takvime", "event Doğum günü yemeği 2026-12-25 16:00"),
    ("cuma 5'te doğum günü buluşması yaz takvime", "event Doğum günü buluşması 2026-12-25 17:00"),
    ("perşembe 4'te diş randevusu yaz takvime", "event Diş randevusu 2026-12-24 16:00"),
    ("bugün takvimimdeki etkinlikleri söyle", "agenda 2026-12-24"),
    ("ertesi gün programımda ne var", "agenda 2026-12-25"),
    ("perşembe randevularım ne", "agenda 2026-12-24"),
    ("yarın ajandam ne diyor", "agenda 2026-12-25"),
    ("yarın sabah programım ne", "agenda 2026-12-25"),
    ("alarmları temizle hepsini", "silence all"),
    ("tüm alarmları temizle", "silence all"),
    ("alarmları temizle", "silence all"),
    ("alarmı temizle", "silence the only one"),
    ("hafta sonu alarmını kaldır", "-"),
    ("her gün alarmını kaldır", "-"),
    ("bir saatlik sayacı kapat", "-"),
])
func understandsEventsAgendaAndSilence(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Guards against a wrong job when a word does not decide.
@Test(arguments: [
    ("Ayça'ya hediye almayı yarın on ikide hatırlat", "remind Ayça'ya hediye al 2026-12-25 12:00"),
    ("hafta içi her sabah altı kırk beşe alarm kur", "alarm 2026-12-25 06:45 days [2, 3, 4, 5, 6]"),
    ("ayın 29'unda saat üçte diş randevusu ekle takvime", "event Diş randevusu 2026-12-29 15:00"),
    ("ayın otuzunda saat üçte toplantı ekle takvime", "event Toplantı 2026-12-30 15:00"),
    ("ayın 29'unda saat 2'de noterde işim var takvime kaydet", "event Noterde işim 2026-12-29 14:00"),
    ("sayaçların hepsini iptal et", "silence timers"),
    ("kurulu ne kadar alarm varsa hepsini sil", "silence all"),
    ("yedi buçuk alarmını kaldır", "silence 07:30?"),
    ("adı ilaç olan alarmı sil", "silence ilaç"),
    ("adı okul olan alarmı kaldır", "silence okul"),
    ("ne kadar alarm varsa hepsini kapat", "silence all"),
    ("pazartesi günü programımı oku", "agenda 2026-12-28"),
    ("pazartesi günü programımda ne var acaba", "agenda 2026-12-28"),
    ("bugün programımı göster", "agenda 2026-12-24"),
    ("altı dakika say", "timer 360"),
    ("on iki dakika geri say", "timer 720"),
    ("on iki dakika geri sayım başlat", "timer 720"),
    ("yarın sabah 7'ye okul için alarm kur", "alarm 2026-12-25 07:00 Okul"),
    ("cuma akşam 8'e ilaç alarmı kur", "alarm 2026-12-25 20:00 İlaç"),
    ("yarın sabah 5:30'a otobüs için alarm kur", "alarm 2026-12-25 05:30 Otobüs"),
    ("pazartesi sabah 6'da iş alarmı kur", "alarm 2026-12-28 06:00 İş"),
    ("cuma 8'de beni uyandır", "alarm 2026-12-25 08:00"),
    ("her sabah 6:30'da beni uyandır", "alarm 2026-12-25 06:30 days [1, 2, 3, 4, 5, 6, 7]"),
    ("yarın sabah 6:45'te beni kaldır", "alarm 2026-12-25 06:45"),
    ("anneme gitmeyi yarın dokuzda hatırlat", "remind Anneme git 2026-12-25 09:00"),
    ("Kerem'e kitabı vermeyi yarın 4'te hatırlat", "remind Kerem'e kitabı ver 2026-12-25 16:00"),
    ("Doruk'a dönmeyi saat 11'de hatırlat", "remind Doruk'a dön 2026-12-25 11:00"),
    ("yarın sabah 8:30'da sınav ekle takvime", "event Sınav 2026-12-25 08:30"),
    ("bu akşam 7:15'te yemek ekle takvime", "event Yemek 2026-12-24 19:15"),
    ("yarın sabah 7:45'te spor yapmayı hatırlat", "remind Spor yap 2026-12-25 07:45"),
    ("cuma akşam 8:20'de görüşme ekle takvime", "event Görüşme 2026-12-25 20:20"),
    ("bütün sayaçları kaldır", "silence timers"),
    ("tüm zamanlayıcıları kapat", "silence timers"),
    ("sayaçları durdur", "silence timers"),
    ("hafta sonu her sabah yedi on beşe alarm kur", "alarm 2026-12-26 07:15 days [1, 7]"),
    ("her gün akşam sekiz otuza ilaç alarmı kur", "alarm 2026-12-24 20:30 days [1, 2, 3, 4, 5, 6, 7] İlaç"),
    ("hafta içi her akşam yedi buçuka yemek alarmı kur", "alarm 2026-12-24 19:30 days [2, 3, 4, 5, 6] Yemek"),
    ("salı ve perşembe sabah altı on beşe alarm kur", "alarm 2026-12-29 06:15 days [3, 5]"),
    ("hafta içi her sabah altı kırk beşe beni uyandır", "alarm 2026-12-25 06:45 days [2, 3, 4, 5, 6]"),
    ("hafta sonu her sabah yediyi çeyrek geçe alarm kur", "alarm 2026-12-26 07:15 days [1, 7]"),
    ("ayın otuz birinde sabah dokuzda kuaför randevusu ekle takvime", "event Kuaför randevusu 2026-12-31 09:00"),
])
func restoresGuardsAndUnderstandsBlindClasses(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Exclusions next to a day, narrow corrections, past days of the month,
/// titles that end in a pointing word or carry a second verb, names after the command, day chains, spoken clocks,
/// fillers, reminders and the agenda, near and fact words people really use.
@Test(arguments: [
    ("yarın sabah yedide okul alarmı kur", "alarm 2026-12-25 07:00 Okul"),
    ("yarın yedide spor için alarm kur", "alarm 2026-12-25 07:00 Spor"),
    ("İzmir'de değil Ankara'da yarın hava nasıl olacak", "weather 2026-12-25 Ankara"),
    ("yok yok eczane değil en yakın hastane nerede", "near hastane"),
    ("bugün değil yarın öğlen ilaç almayı hatırlat", "remind İlaç al 2026-12-25 12:00"),
    ("ayın yirmi dördünde saat üçte toplantı ekle takvime", "event Toplantı 2026-12-24 15:00"),
    ("ayın otuz birinde sabah yedide alarm kur", "alarm 2026-12-31 07:00"),
    ("Deniz'in mezuniyetini 12 Ocak akşam yedide hatırlat", "remind Deniz'in mezuniyeti 2027-01-12 19:00"),
    ("süt almayı yarın akşam sekizde hatırlat", "remind Süt al 2026-12-25 20:00"),
    ("yarın yedide alarm kur adı spor olsun", "alarm 2026-12-25 07:00 Spor"),
    ("yarın dokuzda alarm kur", "alarm 2026-12-25 09:00"),
    ("yarın dokuzda alarm kur adı öğle yemeği olsun", "alarm 2026-12-25 09:00 Öğle yemeği"),
    ("yarın dokuzda alarm kur adı akşam ilacı", "alarm 2026-12-25 09:00 Akşam ilacı"),
    ("yarın dokuzda alarm kur adı", "-"),
    ("yarın sekizde öğle ilacı alarmı kur", "-"),
    ("yarın saat 8'de akşam beni uyandır", "alarm 2026-12-25 20:00"),
    ("yarın saat 8'de akşam alarmı kur", "alarm 2026-12-25 20:00"),
    ("yarın yedide sabah akşam alarm kur", "-"),
    ("yarın yedide öğle yemeği ekle takvime", "-"),
    ("her gün dokuzda cuma raporu alarmı kur", "-"),
    ("Elbise almayı hatırlat", "remind Elbise al"),
    ("süt almayı unutturma", "remind Süt al"),
    ("süt almayı unuttur", "-"),
    ("bana bu günü unutturur musun", "-"),
    ("şişe almayı hatırlat", "remind Şişe al"),
    ("cuma sekizde alarm koy adı fırın", "alarm 2026-12-25 08:00 Fırın"),
    ("pazar sabah on birde alarm ayarla adı spor salonu", "alarm 2026-12-27 11:00 Spor salonu"),
    ("salı sabah altıda alarm kur adı erken kalkış olsun", "alarm 2026-12-29 06:00 Erken kalkış"),
    ("pazartesi çarşamba cuma yedide alarm kur", "alarm 2026-12-25 07:00 days [2, 4, 6]"),
    ("salıları ve perşembeleri yedide alarm kur", "alarm 2026-12-29 07:00 days [3, 5]"),
    ("her cumartesi ve pazar sabah yedide alarm kur", "alarm 2026-12-26 07:00 days [1, 7]"),
    ("perşembeleri akşam altıda alarm kur", "alarm 2026-12-24 18:00 days [5]"),
    ("beşi yirmi geçe uyandır", "alarm 2026-12-25 05:20"),
    ("onu on geçe beni uyandır", "alarm 2026-12-25 10:10"),
    ("yediyi çeyrek geçe çalsın", "alarm 2026-12-24 19:15"),
    ("yarın dokuzu kırk geçe çalsın", "alarm 2026-12-25 09:40"),
    ("her sabah sekize on kala beni uyandır", "alarm 2026-12-25 07:50 days [1, 2, 3, 4, 5, 6, 7]"),
    ("bütün alarmları sil gitsin", "silence all"),
    ("programımı okusana", "agenda 2026-12-24"),
    ("yarın programımı okusana", "agenda 2026-12-25"),
    ("pazartesi günü programımı okusana", "agenda 2026-12-28"),
    ("süt almayı unutturma bana", "remind Süt al"),
    ("kargoyu teslim almayı unutturma", "remind Kargoyu teslim al"),
    ("cumartesi sabah dokuzda faturaları ödemeyi unutturma", "remind Faturaları öde 2026-12-26 09:00"),
    ("yarın ne yazıyor", "agenda 2026-12-25"),
    ("bugün neyim var", "agenda 2026-12-24"),
    ("yarın bir şeyim var mı", "agenda 2026-12-25"),
    ("cuma günü programımda ne yazıyor", "agenda 2026-12-25"),
    ("en yakın benzinci neresi", "near benzinlik"),
    ("eczane neresi", "near eczane"),
    ("en yakını market mi", "near market"),
    ("hangi sürümündeyim", "fact version"),
    ("hafızada ne kadar yer kalmış", "fact storage"),
    ("telefonda ne kadar boş yer kalmış", "fact storage"),
])
func followsMainRulesWithoutBlindClasses(sentence: String, expected: String) {
    #expect(short(Reflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}

/// Whoever is not sure of every word has to leave it to somebody who is.
@Test(arguments: [
    "Yediye, yok sekize alarm kur", "Alarmı kurma", "Yarın yediye alarm kur ve Ali'ye yaz", "Yarın yediye alarm kur ve yaz", "Alarm kur",
    "Saat uygulamasındaki alarmı sil", "Alarm sesini kapat", "Yediye alarm kur ve sekizdekini sil", "Alarmı 8'e al", "Pazartesi günleri yedideki alarmı sil",
    "Ali'ye geç kalacağım yaz", "Annemi ara", "WhatsApp'ı aç", "Wi-Fi'ı kapat", "Saat kaçta kalkmam lazım", "Listeye süt ekle",
    "Hava durumunu Ali'ye yaz", "Bana bir hikaye anlat", "Yarın dokuzda bankaya gitmem gerektiğini hatırlat", "Pilimi neden bu kadar çabuk bitiyor",
    "Takvimimdeki toplantıyı sil", "Yarın saat üçte ne yapıyorum", "İki saat sonra hava nasıl olacak", "Saat 25'e alarm kur", "",
    "Son gelen mesajı oku", "Yarınki toplantıyı saat dörde al", "Toplantıyı iptal et", "Her gün yedide çöpü çıkarmayı hatırlat",
    "annem hep yarın şemsiye almayı hatırlatır bana", "eve varınca çiçekleri sulamamı hatırlat", "Ali'ye yarın toplantıyı hatırlat diye mesaj at",
    "ocağın 3'ünde sabah 10'da sigortayı yenilememi hatırlat", "her ayın 1inde aidatı yatırmamı hatırlat", "Mehmet beni arayınca borcunu sormamı hatırlat",
    "her iki saatte bir su içmemi hatırlat", "takvimime salı 10'da sunum diye bir şey ekle",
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
    (#"{"kind":"here","place":"home"}"#, "here home"),
    (#"{"kind":"watch","place":"work"}"#, "watch work"),
    (#"{"kind":"weather","day":"2026-12-24","place":"Ankara"}"#, "weather 2026-12-24 Ankara"),
    (#"{"kind":"alarm","days":[],"text":""}"#, "-"),
    (#"{"kind":"alarms"}"#, "alarms"),
    (#"{"kind":"silence","text":"14:00"}"#, "silence 14:00"),
    (#"{"kind":"silence","text":"alarms"}"#, "silence all"),
    (#"{"kind":"silence","text":"timers"}"#, "silence timers"),
    (#"{"kind":"silence","text":"okul"}"#, "-"),
])
func readsWhatTheMacWrites(line: String, expected: String) throws {
    #expect(short(try JSONDecoder().decode(WireOrder.self, from: Data(line.utf8)).order(in: calendar)) == expected)
}

/// The wrong alarm would be missed in the morning, so nobody is chosen when it is not clear.
@Test func choosesTheAlarmThatIsMeant() {
    let friday = format.date(from: "2026-12-25 00:00")!
    let alarm = { (hour: Int, name: String, day: Date?) in WaitingAlarm(id: UUID(), name: name, hour: hour, minute: 0, day: day) }
    let morning = alarm(7, "Okul", friday), evening = alarm(19, "", nil), noon = alarm(14, "Deneme toplantısı", friday)
    let at = { (hour: Int, isOpen: Bool, day: Date?) in Silenced.alarm(.init(hour: hour, minute: 0, isOpen: isOpen, day: day)) }
    #expect(at(7, true, nil).choose(from: [morning, evening, noon]) == [morning])
    #expect(at(7, true, nil).choose(from: [evening, noon]) == [evening])
    #expect(at(7, false, nil).choose(from: [evening]).isEmpty)
    #expect(at(14, false, friday).choose(from: [morning, noon]) == [noon])
    #expect(at(14, false, friday.addingTimeInterval(86400)).choose(from: [noon]).isEmpty)
    #expect(Silenced.alarm(nil).choose(from: [noon]) == [noon] && Silenced.alarm(nil).choose(from: [noon, evening]).isEmpty)
    #expect(Silenced.named("okul").choose(from: [morning, evening, noon]) == [morning] && Silenced.named("Toplantı").choose(from: [morning, evening, noon]) == [noon])
    #expect(Silenced.named("spor").choose(from: [morning, evening, noon]).isEmpty && Silenced.named("okul").choose(from: [morning, alarm(8, "Okul", friday)]).isEmpty)
    #expect(Silenced.everyAlarm.choose(from: [morning, evening]).count == 2 && Silenced.timers.choose(from: [morning]).isEmpty)
}
