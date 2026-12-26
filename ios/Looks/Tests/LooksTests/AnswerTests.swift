import Testing

@testable import Looks

/// Answers as they really come, from the Mac, from the web and from the phone itself. Names and places are invented.
enum Said {
    static let day = "Üç randevun var, akşam yağmurlu. 09.30'da diş hekimi, Merkez Kliniği, 2. kat. 13.00'te Elif'le öğle yemeği, Liman Lokantası. 17.45'te veli toplantısı, okulda B salonu. Akşam 4 derece ve yağmurlu. Eve dönerken trafik yoğun olabilir, toplantıdan sonra 25 dakika sürer. Yarın sabah için alarmın 07.00'ye kurulu."
    static let agenda = "Yarın: 09.30 Diş hekimi, 13.00 Elif'le öğle yemeği, 15.00 Bütçe toplantısı, 17.45 Veli toplantısı, 20.00 Sinema, 22.15 Uçuş ve 2 şey daha."
    static let colon = "Üç randevun var: 09.30'da diş hekimi, 13.00'te Elif'le öğle yemeği, 17.45'te veli toplantısı. Akşam yağmur bekleniyor, eve dönerken trafik yoğun olabilir."
    static let alarms = "Kurduğum 3 alarm: yarın 07.00 İş, hafta içi her gün 07.30 Okul, cumartesi 09.00 Pazar alışverişi. Saat uygulamasındakileri göremiyorum."
    static let weather = "Yarın Oulu'da kar var, dışarısı soğuk. En yüksek 2°, en düşük -1°. Yağış ihtimali %40. Öğleden sonra rüzgâr artıyor, akşama doğru diniyor ve gece hava açıyor."
    static let week = "Hafta boyunca hava değişken, hafta sonu ısınıyor.\nPazartesi: 3°, karlı\nSalı: 1°, bulutlu\nÇarşamba: -4°, açık\nPerşembe: 0°, sisli\nCuma: 6°, güneşli"
    static let pharmacies = "En yakını Merkez Eczanesi, 350 metre. Yedi eczane daha açık: Çınar Eczanesi, 600 m, 20.00'ye kadar; İstasyon Eczanesi, 900 m, 22.00'ye kadar; Güneş Eczanesi, 1,2 km, 20.00'ye kadar; Liman Eczanesi, 1,4 km, 21.00'e kadar."
    static let pharmacySentences = "Yakınında üç nöbetçi eczane buldum. Merkez Eczanesi, 350 metre, Atatürk Cad. No: 12. Çınar Eczanesi, 600 metre, İstiklal Sok. No: 4. Dr. Ayşe Kaya Eczanesi, 1,2 km, Liman Mah. sabaha kadar açık."
    static let recipe = "Mercimek çorbası 35 dakikada hazır. Malzemeler: 1,5 su bardağı kırmızı mercimek, 1 soğan, 1 havuç, 2 yemek kaşığı tereyağı, 7 su bardağı su, tuz. Soğanı ve havucu doğra, tereyağında 5 dakika kavur. Yıkanmış mercimeği ve suyu koy, kapağı kapalı 25 dakika kısık ateşte pişir. Blenderdan geçir, limonla servis et."
    static let numbered = "Wi-Fi parolasını şöyle paylaşırsın:\n1. Ayarlar'ı aç.\n2. Wi-Fi'a dokun.\n3. Ağın yanındaki bilgi düğmesine bas, 5 saniye bekle.\n4. Parolayı kopyala."
    static let inlineSteps = "Lastiği dört adımda değiştirirsin, acele etme ve düz bir yerde dur. 1. El frenini çek. 2. Bijonları gevşet. 3. Krikoyla kaldır. 4. Yedeği tak ve bijonları sık."
    static let sums = "Bu ay 17.630,50 TL harcadın, geçen aydan biraz fazla. Kira 12.000 TL, market 4.350 TL, faturalar 1.280,50 TL. En çok harcama 15 Aralık'ta yapılmış."
    static let news = "Meclis bütçeyi kabul etti. Oylama gece yarısından sonra bitti, 312 vekil evet dedi. Muhalefet eğitim payının az olduğunu söylüyor ve konuyu Anayasa Mahkemesi'ne götürecek. Yeni bütçe 1 Ocak'ta yürürlüğe giriyor."
    static let oneLong = "Kuzey ışıkları, Güneş'ten gelen elektrik yüklü parçacıkların Dünya'nın manyetik alanına takılıp kutuplara yönelmesi ve orada yüz kilometre kadar yukarıda oksijen ve azota çarparak onları parlatmasıyla oluşur, en iyi de eylülle mart arasında, gece yarısına yakın görülür."
    static let shopping = "Alışveriş listende sekiz şey var:\n- Süt\n- Ekmek\n- 2 kg domates\n- 1 düzine yumurta\n- Peynir, az yağlı\n- Zeytin\n- 6 şişe su\n- Kahve vb."
    static let bareList = "- Ayşe Yılmaz, Zürih\n- Mehmet Demir\n- Elif Şahin\n- Dr. Can Öz"
    static let film = "\"Uzak Kıyı\" bu akşam üç salonda oynuyor. Saat 14.30'da Liman Sineması. Saat 19.00'da Merkez, 3. salon. 21.45'te Park AVM, altyazılı."
    static let flight = "Uçağın zamanında kalkıyor, bavul hakkın 23 kg. 29 Aralık'ta 08:15'te İstanbul Havalimanı, F kapısı. İniş 11:40. Aktarma yok. Bilet 3.499,90 TL."
    static let short = "Yarın kar var, en fazla 2 derece."
    static let word = "Evet."
    static let yes = "Evet. Alarmın yarın 07.00'ye kurulu. Ondan önce saat 06.30'da bir hatırlatman daha var, ilaçlarını almak için. Başka bir şey görünmüyor, rahat uyu."
    static let abbreviations = "Randevuyu Prof. Dr. Ayşe Kaya'yla Atatürk Cad. üzerindeki klinikte ayarladım. Yanında kimlik, reçete, tahlil sonuçları vb. getirmen gerekiyor. T.C. kimlik numaran yeterli olur. M. Kemal Bey de orada."
    static let decimals = "Euro bugün biraz yükseldi, geçen haftanın üstünde. Euro 42,85 TL, dolar 39,10 TL, sterlin 49,72 TL. iOS 27.2 sürümünde uygulama bunu kendisi gösteriyor."
    static let score = "Maç 2-1 bitti, iki gol de ikinci yarıda geldi. 54. dakikada penaltı oldu. Sonraki maç 3 Ocak Cumartesi günü. Takım 38 puanla ikinci sırada, lider 41 puan."
    static let open = "Market 22.00'ye kadar açık, acele etmene gerek yok. 09.00'dan önce açılmıyor. 5 dakika sonra otobüs var. 14.30'a kadar kargo teslim ediliyor. Pazar günleri kapalı."
    static let question = "Hangi Ali'yi arayayım, rehberde üç tane var? Ali Kaya geçen hafta aradığın kişi. Ali Demir iş yerinden, Ali Usta ise tamirci! Birini söylemen yeter."
    static let mail = "En son Banka'dan bir e-posta gelmiş, dün 18.42'de. Konusu: Hesap özetin hazır. İçinde son ödeme tarihinin 5 Ocak olduğu yazıyor, asgari tutar 1.250 TL."
    static let trip = "Arabayla 2 saat 40 dakika sürüyor, yol açık. Mesafe 214 km. Benzin yaklaşık 620 TL. İlk mola için en uygun yer Bolu, 110 km sonra. (Kar lastiği şart, 1 Aralık'tan beri.)"
    static let endless = String(repeating: "a", count: 200)

    static let long = [
        day, agenda, colon, alarms, weather, week, pharmacies, pharmacySentences, recipe, numbered, inlineSteps, sums, news, oneLong, shopping, bareList, film, flight, yes, abbreviations, decimals,
        score, open, question, mail, trip, endless,
    ]
    static let all = long + [short, word]
}

private typealias Row = Answer.Row

@Suite("An answer row by row")
struct AnswerTests {
    @Test("no word gets lost or becomes another one", arguments: Said.long)
    func whole(text: String) throws {
        let answer = Answer(text), under = try #require(answer.unfolded)
        #expect(Answer.words(of: under) == Answer.words(of: text))
        // the essence says nothing that is not said anyway, and is short enough for the largest letters
        #expect(answer.essence.count <= 91)
        let start = answer.essence.split(whereSeparator: { " …".contains($0) }).map { $0.trimmingCharacters(in: [",", ":"]) }
        let words = text.split(whereSeparator: \.isWhitespace).map { $0.trimmingCharacters(in: [",", ":"]) }.filter { $0 != "-" }
        #expect(words.first?.hasPrefix(start.joined(separator: " ")) == true || Array(words.prefix(start.count)) == start, "\(start)")
    }

    @Test("a short answer stays as it is", arguments: [Said.short, Said.word, "Oulu: yarın karlı, en yüksek 2°, en düşük -1°, yağış ihtimali %40.", "Süt\nEkmek\nYumurta", ""])
    func short(text: String) { #expect(Answer(text).essence == text && Answer(text).unfolded == nil) }

    @Test("times stand on the left, places below, and prose stays prose")
    func day() throws {
        let under = try #require(Answer(Said.day).unfolded)
        #expect(under.headline == "Üç randevun var, akşam yağmurlu.")
        #expect(rows(under) == [
            "09.30'da | diş hekimi | Merkez Kliniği, 2. kat |", "13.00'te | Elif'le öğle yemeği | Liman Lokantası |", "17.45'te | veli toplantısı | okulda B salonu |",
        ])
        #expect(under.blocks.last == .prose("Akşam 4 derece ve yağmurlu. Eve dönerken trafik yoğun olabilir, toplantıdan sonra 25 dakika sürer. Yarın sabah için alarmın 07.00'ye kurulu."))
    }

    @Test("what is found on the left and on the right", arguments: [
        (Said.agenda, ["09.30 | Diş hekimi | |", "22.15 | Uçuş ve 2 şey daha | |"]),
        (Said.colon, ["17.45'te | veli toplantısı | |"]),
        (Said.alarms, ["yarın 07.00 | İş | |", "hafta içi her gün 07.30 | Okul | |", "cumartesi 09.00 | Pazar alışverişi | |"]),
        (Said.weather, [" | En yüksek | | 2°", " | en düşük | | -1°", " | Yağış ihtimali | | %40"]),
        (Said.week, [" | Pazartesi | karlı | 3°", " | Çarşamba | açık | -4°"]),
        (Said.pharmacies, [" | Çınar Eczanesi | 20.00'ye kadar | 600 m", " | Güneş Eczanesi | 20.00'ye kadar | 1,2 km"]),
        (Said.pharmacySentences, [" | Merkez Eczanesi | Atatürk Cad. No: 12 | 350 metre", " | Çınar Eczanesi | İstiklal Sok. No: 4 | 600 metre", " | Dr. Ayşe Kaya Eczanesi | Liman Mah. sabaha kadar açık | 1,2 km"]),
        (Said.recipe, ["1,5 su bardağı | kırmızı mercimek | |", "1 | soğan | |", "2 yemek kaşığı | tereyağı | |", " | tuz | |"]),
        (Said.numbered, ["1. | Ayarlar'ı aç | |", "3. | Ağın yanındaki bilgi düğmesine bas, 5 saniye bekle | |"]),
        (Said.inlineSteps, ["1. | El frenini çek | |", "4. | Yedeği tak ve bijonları sık | |"]),
        (Said.sums, [" | Kira | | 12.000 TL", " | faturalar | | 1.280,50 TL"]),
        (Said.shopping, ["2 kg | domates | |", " | Peynir | az yağlı |", " | Kahve vb. | |"]),
        (Said.bareList, [" | Ayşe Yılmaz | Zürih |", " | Dr. Can Öz | |"]),
        (Said.film, ["Saat 19.00'da | Merkez | 3. salon |", "21.45'te | Park AVM | altyazılı |"]),
        (Said.flight, ["29 Aralık'ta 08:15'te | İstanbul Havalimanı | F kapısı |", " | İniş | | 11:40", " | Bilet | | 3.499,90 TL"]),
        (Said.decimals, [" | Euro | | 42,85 TL", " | sterlin | | 49,72 TL"]),
        (Said.trip, [" | Mesafe | | 214 km", " | Benzin yaklaşık | | 620 TL"]),
    ])
    func found(text: String, expected: [String]) throws {
        let rows = rows(try #require(Answer(text).unfolded))
        for row in expected { #expect(rows.contains(row), "\(rows)") }
    }

    @Test("what is no list does not become one", arguments: [Said.news, Said.yes, Said.abbreviations, Said.open, Said.question, Said.mail, Said.oneLong, Said.endless])
    func prose(text: String) throws { #expect(rows(try #require(Answer(text).unfolded)).isEmpty) }

    @Test("a point does not always end a sentence")
    func points() {
        #expect(Prose.sentences(of: Said.abbreviations).count == 4)
        #expect(Prose.sentences(of: "Saat 14.05. iOS 27.2 çıktı! \"Olur mu?\" 2. Levent'te, Dr. Can Öz vb. gelecek. -4° var.") == [
            "Saat 14.05.", "iOS 27.2 çıktı!", "\"Olur mu?\"", "2. Levent'te, Dr. Can Öz vb. gelecek.", "-4° var.",
        ])
    }

    @Test("the essence is what one wants to know first", arguments: [
        (Said.colon, "Üç randevun var"), (Said.recipe, "Mercimek çorbası 35 dakikada hazır."), (Said.yes, "Evet. Alarmın yarın 07.00'ye kurulu."),
        (Said.agenda, "Yarın: 09.30 Diş hekimi, 13.00 Elif'le öğle yemeği, 15.00 Bütçe toplantısı…"),
        (Said.bareList, "Ayşe Yılmaz, Zürih, Mehmet Demir, Elif Şahin, Dr. Can Öz"),
        (Said.oneLong, "Kuzey ışıkları, Güneş'ten gelen elektrik yüklü parçacıkların Dünya'nın manyetik alanına…"),
    ])
    func essence(text: String, essence: String) { #expect(Answer(text).essence == essence) }

    /// Left column, title, second line, right.
    private func rows(_ under: Answer.Unfolded) -> [String] {
        under.blocks.flatMap { block -> [String] in
            guard case let .rows(rows) = block else { return [] }
            return rows.map { [$0.lead?.text ?? "", $0.title, $0.detail ?? "", $0.trail?.text ?? ""].joined(separator: " | ").replacing("|  |", with: "| |").trimmingCharacters(in: [" "]) }
                .map { $0.hasPrefix("|") ? " \($0)" : $0 }
        }
    }
}
