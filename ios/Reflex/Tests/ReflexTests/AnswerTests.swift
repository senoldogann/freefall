import Foundation
import Testing

@testable import Reflex

private let calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Istanbul")!
    return calendar
}()

/// Friday evening, 25 December 2026.
private let evening = calendar.date(from: DateComponents(year: 2026, month: 12, day: 25, hour: 20))!

private func answer(_ sentence: String) -> String? {
    guard case let .answer(text)? = Reflex(calendar: calendar).order(for: sentence, now: evening) else { return nil }
    return text
}

private func exchange(_ sentence: String) -> Exchange? {
    guard case let .exchange(exchange)? = Reflex(calendar: calendar).order(for: sentence, now: evening) else { return nil }
    return exchange
}

@Suite("Numbers as people say them")
struct AmountTests {
    @Test(arguments: [
        ("15", 15), ("1.250", 1250), ("2,5", 2.5), ("3.5", 3.5), ("on iki", 12), ("yüz", 100), ("iki yüz elli", 250), ("bin beş yüz", 1500), ("bin", 1000), ("üç buçuk", 3.5), ("yarım", 0.5),
        ("iki buçuk milyon", 2_500_000), ("2,5 milyon", 2_500_000), ("1 milyon 200 bin", 1_200_000), ("üç virgül beş", 3.5), ("iki virgül yirmi beş", 2.25), ("sıfır virgül sıfır beş", 0.05),
        ("3 virgül 05", 3.05), ("0.250", 0.25), ("bin dokuz yüz seksen dört", 1984), ("yetmiş üç", 73), ("üç yüz kırk iki bin altı yüz on yedi", 342_617), ("bir milyar", 1_000_000_000),
    ])
    func whole(said: String, value: Double) {
        let all = words(in: said), amount = Amount(at: 0, in: all)
        #expect(amount?.length == all.count && amount.map { NSDecimalNumber(decimal: $0.value).doubleValue } == value, "\(String(describing: amount))")
    }

    @Test(arguments: [("250'nin", "nin", 250), ("yüze", "e", 100), ("yirminin", "nin", 20), ("dörde", "e", 4), ("bin iki yüzü", "u", 1200), ("üçte", "te", 3), ("on beşin", "in", 15)])
    func inflected(said: String, ending: String, value: Int) {
        let amount = Amount(at: 0, in: words(in: said))
        #expect(amount?.ending == ending && amount?.value == Decimal(value), "\(String(describing: amount))")
    }

    /// Two numbers next to each other stay two.
    @Test func apart() {
        let all = words(in: "yirmi otuz")
        #expect(Amount(at: 0, in: all)?.length == 1 && Amount(at: 1, in: all)?.value == 30)
    }
}

@Suite("What is worked out without anybody's help")
struct AnswerTests {
    @Test(arguments: [
        ("15 çarpı 23 kaç", "345 eder."), ("On beş çarpı yirmi üç kaç eder?", "345 eder."), ("15 x 23 kaç eder", "345 eder."), ("15x23", "345 eder."), ("12 + 5", "17 eder."),
        ("125 artı 48", "173 eder."), ("1000 eksi 375 kaç yapar", "625 eder."), ("144 bölü 12 kaç", "12 eder."), ("3 artı 4 çarpı 5 kaç", "23 eder."), ("10 bölü 3 kaç", "3,33 eder."),
        ("5 eksi 8 kaç", "-3 eder."), ("7 bölü 0 kaç", "Sıfıra bölünmez."), ("2,5 çarpı 4 kaç eder", "10 eder."), ("bin iki yüz elli çarpı on iki ne kadar", "15.000 eder."),
        ("250'nin yüzde 18'i kaç", "45 eder."), ("250'nin %18'i kaç", "45 eder."), ("iki yüzün yüzde yirmisi ne kadar eder", "40 eder."), ("80'in yarısı kaç", "40 eder."),
        ("144'ün karekökü kaç", "12 eder."), ("12'nin karesi", "144 eder."), ("90'ın üçte biri kaç", "30 eder."), ("100'ün dörtte üçü kaç", "75 eder."),
        ("1200'ü 3'e böl", "400 eder."), ("15 ile 23'ü çarp", "345 eder."), ("15'le 23'ü topla", "38 eder."), ("1000'den 375'i çıkar", "625 eder."), ("80'e 20 ekle", "100 eder."), ("30'u 10'a böl", "3 eder."), ("0.125 çarpı 8 kaç", "1 eder."),
    ])
    func sums(said: String, told: String) { #expect(answer(said) == told) }

    @Test(arguments: [
        ("5 mil kaç kilometre", "5 mil, 8,05 kilometre eder."), ("beş mil kaç km eder", "5 mil, 8,05 kilometre eder."), ("100 fahrenheit kaç derece", "100 fahrenheit, 37,78 derece eder."),
        ("30 derece kaç fahrenheit", "30 derece, 86 fahrenheit eder."), ("180 santim kaç feet", "180 santimetre, 5,91 feet eder."), ("2 kilo kaç gram", "2 kilo, 2.000 gram eder."),
        ("yarım kilo kaç gram", "0,5 kilo, 500 gram eder."), ("10 inç kaç santim", "10 inç, 25,4 santimetre eder."), ("1 su bardağı kaç mililitre", "1 su bardağı, 200 mililitre eder."),
        ("3 saat kaç dakika", "3 saat, 180 dakika eder."), ("5 dönüm kaç metrekare", "5 dönüm, 5.000 metrekare eder."), ("10 mili kilometreye çevir", "10 mil, 16,09 kilometre eder."),
        ("5km kaç mil", "5 kilometre, 3,11 mil eder."), ("10 pound kaç kilo", "10 libre, 4,54 kilo eder."), ("3 gram kaç kilo", "3 gram, 0,003 kilo eder."),
    ])
    func measures(said: String, told: String) { #expect(answer(said) == told) }

    @Test(arguments: [
        ("15 Haziran'a kaç gün var", "15 Haziran 2027, salı: 172 gün var."), ("15 hazirana kaç gün kaldı", "15 Haziran 2027, salı: 172 gün var."), ("yılbaşına kaç gün var", "1 Ocak 2027, cuma: 7 gün var."),
        ("pazartesiye kaç gün var", "28 Aralık 2026, pazartesi: 3 gün var."), ("yılbaşına kaç hafta kaldı", "1 Ocak 2027, cuma: 1 hafta var."), ("29 Mayıs hangi gün", "29 Mayıs 2027, cumartesi."),
        ("yarın günlerden ne", "26 Aralık 2026, cumartesi."), ("100 gün sonra günlerden ne", "4 Nisan 2027, pazar."), ("23 Nisan hangi güne denk geliyor", "23 Nisan 2027, cuma."),
    ])
    func days(said: String, told: String) { #expect(answer(said) == told) }

    @Test(arguments: [
        ("100 dolar kaç lira", Exchange(amount: 100, from: .dollar, into: .lira)), ("yüz dolar kaç lira eder", Exchange(amount: 100, from: .dollar, into: .lira)), ("dolar kaç lira oldu", Exchange(amount: 1, from: .dollar, into: .lira)),
        ("dolar ne kadar", Exchange(amount: 1, from: .dollar, into: .lira)), ("euro kaç", Exchange(amount: 1, from: .euro, into: .lira)), ("sterlin kuru ne", Exchange(amount: 1, from: .pound, into: .lira)),
        ("50 euro kaç dolar", Exchange(amount: 50, from: .euro, into: .dollar)), ("1000 lira kaç euro", Exchange(amount: 1000, from: .lira, into: .euro)), ("250$ kaç TL", Exchange(amount: 250, from: .dollar, into: .lira)),
        ("€50 kaç lira", Exchange(amount: 50, from: .euro, into: .lira)), ("100 doları liraya çevir", Exchange(amount: 100, from: .dollar, into: .lira)), ("500 isveç kronu kaç euro", Exchange(amount: 500, from: .swedish, into: .euro)),
        ("2 bin 500 avro kaç lira", Exchange(amount: 2500, from: .euro, into: .lira)),
    ])
    func money(said: String, meant: Exchange) { #expect(exchange(said) == meant) }

    @Test func rates() {
        let rates: [Exchange.Currency: Decimal] = [.dollar: Decimal(string: "1.0695")!, .lira: Decimal(string: "55.1905")!]
        #expect(Exchange(amount: 100, from: .dollar, into: .lira).answer(rates: rates, of: "24 Aralık") == "100 dolar, 24 Aralık kuruyla 5.160,40 TL.")
        #expect(Exchange(amount: 10, from: .euro, into: .dollar).answer(rates: rates, of: "24 Aralık") == "10 euro, 24 Aralık kuruyla 10,70 $.")
        #expect(Exchange(amount: 1, from: .lira, into: .euro).answer(rates: rates, of: "24 Aralık") == "1 lira, 24 Aralık kuruyla 0,0181 €.")
        #expect(Exchange(amount: 1, from: .yen, into: .lira).answer(rates: rates, of: "24 Aralık") == nil)
        #expect(Turkish.spoken("100 dolar, 24 Aralık kuruyla 5.160,40 TL.") == "yüz dolar, yirmi dört Aralık kuruyla beş bin yüz altmış lira kırk kuruş.")
    }

    /// More than nine digits are an amount only with the points in it; a telephone number has none.
    @Test(arguments: [
        ("3.000.000.000 eder.", "üç milyar eder."), ("20.000.000 dolar, 24 Aralık kuruyla 1.032.000.000 TL.", "yirmi milyon dolar, yirmi dört Aralık kuruyla bir milyar otuz iki milyon lira."),
        ("2.000.000.000 TL", "iki milyar lira"), ("-3.000.000.000 eder.", "eksi üç milyar eder."), ("₺1.250", "bin iki yüz elli lira"), ("0,0181 €", "sıfır virgül sıfır bir sekiz bir avro"),
    ])
    func large(shown: String, said: String) { #expect(Turkish.spoken(shown) == said) }

    /// The clocks go forward in between, and it is the day that counts.
    @Test func summer() {
        var there = calendar
        there.timeZone = TimeZone(identifier: "Europe/Helsinki")!
        let late = there.date(from: DateComponents(year: 2026, month: 12, day: 25, hour: 23, minute: 30))!
        #expect(Reflex(calendar: there).order(for: "100 gün sonra günlerden ne", now: late) == .answer("4 Nisan 2027, pazar."))
        let newYear = there.date(from: DateComponents(year: 2027, month: 1, day: 1, hour: 9))!
        #expect(Reflex(calendar: there).order(for: "1 Ocak'a kaç hafta kaldı", now: newYear) == .answer("1 Ocak 2027, cuma: bugün."))
    }

    @Test func chance() {
        let reflex = Reflex(calendar: calendar)
        #expect(reflex.order(for: "yazı tura at", now: evening) == .chance(.coin) && reflex.order(for: "zar atar mısın", now: evening) == .chance(.dice))
        #expect(reflex.order(for: "1 ile 10 arasında bir sayı söyle", now: evening) == .chance(.number(1...10)))
        #expect(reflex.order(for: "bir ile yüz arasında rastgele bir sayı tut", now: evening) == .chance(.number(1...100)))
        #expect(reflex.order(for: "yirmi ile beş yüz arasında bir sayı söyle", now: evening) == .chance(.number(20...500)))
        #expect(reflex.order(for: "10'la 200 arasında bir sayı söyle", now: evening) == .chance(.number(10...200)))
    }

    /// Whoever says anything more than that means more, too.
    @Test(arguments: [
        "Ali'ye 100 dolar gönder", "2 artı 1 ev bul", "100 dolar kaç lira olur diye Ali'ye yaz", "5 mil koş", "3 saat kaldı", "250", "yüzde 20", "3-1", "saat kaç", "kaç kilo verdim", "10 dolar", "WhatsApp'ta 5 mesaj var mı",
        "5 kilo kaç metre", "doğum günüme kaç gün var", "15 Haziran'a toplantı koy", "dolar al", "zarı bana ver diye yaz", "50 lira kaç", "iki kere vur", "yazı tipini büyüt", "15/6",
        "onu üçe böl", "ona 20 ekle", "onun yarısı kaç", "onun karesi kaç", "15 ile onu çarp", "250'den onu çıkar", "yirmi beş arasında bir sayı söyle",
    ])
    func more(said: String) {
        let order = Reflex(calendar: calendar).order(for: said, now: evening)
        switch order {
        case .answer, .exchange, .chance: Issue.record("\(said) was answered with \(String(describing: order))")
        default: break
        }
    }
}
