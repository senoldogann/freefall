import Foundation
import Testing

@testable import Reflex

@Test(arguments: [
    ("Alarm yarın 07.00'de çalacak.", "Alarm yarın yedide çalacak."),
    ("Alarm yarın 06.30'da çalacak.", "Alarm yarın altı buçukta çalacak."),
    ("Alarmı 06.30'a kur, 06.30'u kaçırma, 06.30'un alarmı.", "Alarmı altı buçuğa kur, altı buçuğu kaçırma, altı buçuğun alarmı."),
    ("Toplantın 14.30'da başlıyor.", "Toplantın on dört otuzda başlıyor."),
    ("Dişçi randevusu takvimde: yarın 15.45.", "Dişçi randevusu takvimde: yarın on beş kırk beş."),
    ("Randevun 15 Ocak Perşembe saat 09:45'te.", "Randevun on beş Ocak Perşembe saat dokuz kırk beşte."),
    ("Saat 13.05, tren 13.20'de.", "Saat on üç sıfır beş, tren on üç yirmide."),
    ("Toplantı 24.12.2026 tarihinde.", "Toplantı yirmi dört Aralık iki bin yirmi altı tarihinde."),
    ("Bugün 24 Aralık 2026, perşembe.", "Bugün yirmi dört Aralık iki bin yirmi altı, perşembe."),
    ("2026'da 365 gün var.", "iki bin yirmi altıda üç yüz altmış beş gün var."),
    ("Pilin %82.", "Pilin yüzde seksen iki."),
    ("Yağmur ihtimali %80, akşam %20'ye düşüyor.", "Yağmur ihtimali yüzde seksen, akşam yüzde yirmiye düşüyor."),
    ("Dışarısı -2°C, hissedilen -7 derece.", "Dışarısı eksi iki derece, hissedilen eksi yedi derece."),
    ("Hesabında 1.250,75 TL var.", "Hesabında bin iki yüz elli lira yetmiş beş kuruş var."),
    ("Faturan 1.250 TL, son ödeme 3 Ocak.", "Faturan bin iki yüz elli lira, son ödeme üç Ocak."),
    ("Uber 12,40 € tuttu.", "Uber on iki avro kırk sent tuttu."),
    ("₺350 ve $20", "üç yüz elli lira ve yirmi dolar"),
    ("500 TL'ye sattı, 500 TL'de kaldı, 500 TL'yi aldı.", "beş yüz liraya sattı, beş yüz lirada kaldı, beş yüz lirayı aldı."),
    ("₺500'ye sattı, 500,50 TL'ye sattı.", "beş yüz liraya sattı, beş yüz lira elli kuruşa sattı."),
    ("2.000.000.000 TL'ye sattı.", "iki milyar liraya sattı."),
    ("Numarası 0532 123 45 67.", "Numarası sıfır beş yüz otuz iki, yüz yirmi üç, kırk beş, altmış yedi."),
    ("Numarası 05321234567.", "Numarası sıfır beş yüz otuz iki, yüz yirmi üç, kırk beş, altmış yedi."),
    ("Doğrulama kodun 482913.", "Doğrulama kodun dört sekiz iki, dokuz bir üç."),
    ("Kod 004217.", "Kod sıfır sıfır dört, iki bir yedi."),
    ("Sürüm 27.2 yüklü.", "Sürüm yirmi yedi nokta iki yüklü."),
    ("Sürüm 27.3.1 yüklü.", "Sürüm yirmi yedi nokta üç nokta bir yüklü."),
    ("1.000.000. sırada, 2.000.000.000. sırada.", "bir milyonuncu sırada, iki milyarıncı sırada."),
    ("15 dk sürer, 3,2 km uzakta.", "on beş dakika sürer, üç virgül iki kilometre uzakta."),
    ("Ekran süresi 4 sa 12 dk.", "Ekran süresi dört saat on iki dakika."),
    ("Yol 1.250.000 m² ve 3 km.", "Yol bir milyon iki yüz elli bin metrekare ve üç kilometre."),
    ("Dosya 2,4 GB, 5G açık.", "Dosya iki virgül dört gigabayt, beş ge açık."),
    ("3. sıradaki e-postayı açtım. 23. kat.", "üçüncü sıradaki e-postayı açtım. yirmi üçüncü kat."),
    ("Saat 3. Sonra çıkarız.", "Saat üç. Sonra çıkarız."),
    ("Yarın 9-10 arası boşsun.", "Yarın dokuz ile on arası boşsun."),
    ("10:00-11:00 arası toplantı var.", "on ile on bir arası toplantı var."),
    ("Skor 3-1, Galatasaray kazandı.", "Skor üç bir, Galatasaray kazandı."),
    ("Dr. Ayşe Yılmaz ile saat 16.00'da.", "doktor Ayşe Yılmaz ile saat on altıda."),
    ("ali@example.com adresine yolladım.", "ali et example nokta com adresine yolladım."),
    ("www.hsl.fi adresini açtım.", "hsl nokta fi adresini açtım."),
    ("1,5 kilo", "bir virgül beş kilo"),
    ("Toplam 1984 adım", "Toplam bin dokuz yüz seksen dört adım"),
    ("Tamam. Bitti.", "Tamam. Bitti."),
    ("Alarm 00.05'te, 00.30'da ve 00.00'da çalacak.", "Alarm gece on iki sıfır beşte, gece on iki buçukta ve gece yarısında çalacak."),
    ("00.00'a kadar, 24.00'dan sonra.", "gece yarısına kadar, gece yarısından sonra."),
    ("Ekmek 5,00 TL, sakız 0,99 TL.", "Ekmek beş lira, sakız doksan dokuz kuruş."),
    ("5,00 TL'ye sattı, 0,99 TL'ye sattı.", "beş liraya sattı, doksan dokuz kuruşa sattı."),
    ("Rüzgâr 5 m/s, hız 90 km/sa, alan 5 m2, dışarısı +2°C.", "Rüzgâr beş metre saniyede, hız doksan kilometre saatte, alan beş metrekare, dışarısı artı iki derece."),
    ("3 km'de dur, 5 GB'lık dosya 5 GB'ye çıktı.", "üç kilometrede dur, beş gigabaytlık dosya beş gigabayta çıktı."),
    ("Numarası +358 40 123 4567, öbürü 040 123 4567.", "Numarası artı üç yüz elli sekiz, kırk, yüz yirmi üç, dört bin beş yüz altmış yedi, öbürü sıfır kırk, yüz yirmi üç, dört bin beş yüz altmış yedi."),
    ("06.30'unda, 06.30'daki alarm.", "altı buçuğunda, altı buçuktaki alarm."),
    ("iOS 18.20, macOS 15.30, sürüm 13.05 yüklü.", "iOS on sekiz nokta yirmi, macOS on beş nokta otuz, sürüm on üç nokta sıfır beş yüklü."),
    ("WhatsApp 2.30 çıktı, 29.12'de, 29.12'ye kadar.", "WhatsApp iki nokta otuz çıktı, yirmi dokuz Aralıkta, yirmi dokuz Aralığa kadar."),
    ("Saat 24:00'te kapanıyor, 24.00'e kadar açık.", "Saat gece yarısında kapanıyor, gece yarısına kadar açık."),
    ("5 kg'lık paket 12 kg'ı geçmez, 3 km'in sonunda.", "beş kiloluk paket on iki kiloyu geçmez, üç kilometrenin sonunda."),
    ("iOS 18.20'de hata var, Sürüm: 27.2 yüklü, sürüm 27.2'ye geç.", "iOS on sekiz nokta yirmide hata var, Sürüm: yirmi yedi nokta iki yüklü, sürüm yirmi yedi nokta ikiye geç."),
    ("WhatsApp 13.05'te açılır.", "WhatsApp on üç sıfır beşte açılır."),
    ("+358401234567", "artı üç beş sekiz dört sıfır bir iki üç dört beş altı yedi"),
    ("25.04'te başlar, 26.04'ten 24.05'e kadar.", "yirmi beş Nisanda başlar, yirmi altı Nisandan yirmi dört Mayısa kadar."),
    ("24.00'teki tren, 00.00'daki sefer, 5 kg'ta.", "gece yarısındaki tren, gece yarısındaki sefer, beş kiloda."),
    ("Saat 13.05", "Saat on üç sıfır beş"),
    ("Alarm 07.00'de", "Alarm yedide"),
    ("07.05'te", "yedi sıfır beşte"),
])
func readsOutLikeAPerson(text: String, expected: String) {
    #expect(Turkish.spoken(text) == expected)
}

@Test(arguments: [
    ("WhatsApp'ta Ali'ye yazdım.", "vatsap'ta Ali'ye yazdım."),
    ("Bunu App Store açar, whatsapp değil.", "Bunu ep stor açar, vatsap değil."),
    ("MacBook'un Wi-Fi ve Bluetooth ayarı, iPhone'da Spotify", "mekbuk'un vayfay ve blutuut ayarı, ayfon'da spotifay"),
    ("Outlook'u açtım, McDonald’s ve Coca-Cola yok", "aut luk'u açtım, mekdonılds ve koka kola yok"),
    ("Şapka, zoomlu macera", "Şapka, zoomlu macera"),
    ("TBMM'de oylama var, NATO'da yok.", "te be me me'de oylama var, NATO'da yok."),
])
func saysForeignNamesTheTurkishWay(text: String, expected: String) {
    #expect(Turkish.sounded(text) == expected)
}

@Test(arguments: [
    ("Toplantın 14.30'da.", "Toplantın 14:30'da."),
    ("Hesabında 1.250,75 TL var.", "Hesabında 1.250,75 TL var."),
    ("Kodun 482913.", "Kodun dört sekiz iki, dokuz bir üç."),
])
func leavesTheRestToAppleSVoice(text: String, expected: String) {
    #expect(Turkish.readable(text) == expected)
}

@Test(arguments: [(1, "de"), (2, "de"), (3, "te"), (4, "te"), (5, "te"), (6, "da"), (7, "de"), (8, "de"), (9, "da"), (10, "da"), (12, "de"), (15, "te"), (20, "de"), (30, "da"), (40, "ta"), (50, "de"), (45, "te"), (0, "da")])
func endsAsItSounds(number: Int, ending: String) {
    #expect(Turkish.locative(number) == ending)
}

@Test func datesAreGregorian() throws {
    var calendar = Calendar(identifier: .coptic)
    calendar.timeZone = try #require(TimeZone(secondsFromGMT: 9 * 3600))
    let date = try #require(ISO8601DateFormatter().date(from: "2026-09-05T15:30:00Z"))
    try #require(calendar.component(.month, from: date) == 13)
    let turkish = Turkish(calendar: calendar)
    #expect(turkish.date(date) == "6 Eylül 2026, pazar")
    #expect(turkish.day(date, now: date.addingTimeInterval(-8 * 86400)) == "6 Eylül pazar")
    #expect(turkish.time(date) == "00.30")
}

@Test func namesDays() {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
    let turkish = Turkish(calendar: calendar)
    let now = calendar.date(from: DateComponents(year: 2026, month: 12, day: 24, hour: 23, minute: 40))!
    let names = [0, 1, 2, 6, 7].map { turkish.day(calendar.date(byAdding: .day, value: $0, to: now)!, now: now) }
    #expect(names == ["bugün", "yarın", "cumartesi günü", "çarşamba günü", "31 Aralık perşembe"])
    // whoever is still up after midnight takes "yarın" for the day that has begun, so the next one has its name
    let night = calendar.date(bySettingHour: 0, minute: 50, second: 0, of: now)!
    #expect([0, 1, 2].map { turkish.day(calendar.date(byAdding: .day, value: $0, to: night)!, now: night) } == ["bugün", "cuma günü", "cumartesi günü"])
    #expect(turkish.days([2, 3, 4, 5, 6]) == "hafta içi her gün")
    #expect(turkish.days([1, 3, 6]) == "salı, cuma ve pazar günleri")
    #expect(Turkish.duration(4_800) == "1 saat 20 dakika")
    #expect(Turkish.dotted("hafta içi her gün 08:00, 19:30") == "hafta içi her gün 08.00, 19.30")
}
