import Foundation
import Testing

@testable import Reflex

@Test(arguments: [
    ("Alarm yarın 07.00'de çalacak.", "Alarm yarın yedide çalacak."),
    ("Alarm yarın 06.30'da çalacak.", "Alarm yarın altı buçukta çalacak."),
    ("Dişçi randevusu takvimde: yarın 15.45.", "Dişçi randevusu takvimde: yarın on beş kırk beş."),
    ("Pilin %82.", "Pilin yüzde seksen iki."),
    ("Yarın en yüksek 2°, en düşük -6°.", "Yarın en yüksek iki derece, en düşük eksi altı derece."),
    ("iOS 27.2 yüklü.", "ayoes yirmi yedi nokta iki yüklü."),
    ("112 GB boş yerin var.", "yüz on iki gigabayt boş yerin var."),
    ("Bugün 24 Aralık 2026, perşembe.", "Bugün yirmi dört Aralık iki bin yirmi altı, perşembe."),
    ("Numarası 05321234567.", "Numarası sıfır beş üç iki bir iki üç dört beş altı yedi."),
    ("Saat 9-10 arası.", "Saat dokuz-on arası."),
    ("1,5 kilo", "bir virgül beş kilo"),
    ("Toplam 1984 adım", "Toplam bin dokuz yüz seksen dört adım"),
    ("Sayı yok.", "Sayı yok."),
])
func readsOutLikeAPerson(text: String, expected: String) {
    #expect(Turkish.spoken(text) == expected)
}

@Test(arguments: [(1, "de"), (2, "de"), (3, "te"), (4, "te"), (5, "te"), (6, "da"), (7, "de"), (8, "de"), (9, "da"), (10, "da"), (12, "de"), (15, "te"), (20, "de"), (30, "da"), (40, "ta"), (50, "de"), (45, "te"), (0, "da")])
func endsAsItSounds(number: Int, ending: String) {
    #expect(Turkish.locative(number) == ending)
}

@Test func namesDays() {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
    let turkish = Turkish(calendar: calendar)
    let now = calendar.date(from: DateComponents(year: 2026, month: 12, day: 24, hour: 23, minute: 40))!
    let names = [0, 1, 2, 6, 7].map { turkish.day(calendar.date(byAdding: .day, value: $0, to: now)!, now: now) }
    #expect(names == ["bugün", "yarın", "cumartesi günü", "çarşamba günü", "31 Aralık perşembe"])
    #expect(turkish.days([2, 3, 4, 5, 6]) == "hafta içi her gün")
    #expect(turkish.days([1, 3, 6]) == "salı, cuma ve pazar günleri")
    #expect(Turkish.duration(4_800) == "1 saat 20 dakika")
}
