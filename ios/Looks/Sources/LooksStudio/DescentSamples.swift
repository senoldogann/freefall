import Looks

/// Requests for the picture of a descent: one of many kinds of steps, a long one, a short one, one that came to nothing, and one with too much to say.
public enum DescentSamples {
    public static var all: [(name: String, descent: Descent)] { [("train", train), ("exam", exam), ("short", short), ("failed", failed), ("crowded", crowded)] }

    /// The times are those of a run of the benchmark (A06, 2026-12-30).
    static var train: Descent {
        Descent(
            said: said("22 Mart’ta Brackwell’den Highmarsh’a en ucuz iade edilebilir tren, iki kişi, yan yana, bir bisikletle.", "The cheapest refundable train from Brackwell to Highmarsh on 22 March, for two, side by side, with a bicycle."),
            moments: [
                moment(0, "Söyledin", "You said it", "", "", .said),
                moment(1.2, "Northline açıldı", "Opened Northline", "", "", .step),
                moment(4.6, "Form dolduruldu", "Filled in the form", "gün, saat, iki yolcu, tek aktarma", "day, time, two people, one change", .step),
                moment(8.3, "40 bağlantı okundu", "Read 40 connections", "en ucuz uygun: 07:16", "cheapest that fits: 7:16 AM", .step),
                moment(13.9, "Standard bilet seçildi", "Chose a Standard fare", "24 saat öncesine kadar iade", "refund until 24 hours before", .step),
                moment(18.2, "Yan yana koltuk", "Seats side by side", "sessiz vagon 5, 1C ve 1D", "quiet coach 5, 1C and 1D", .step),
                moment(20.9, "Valiz ve bisiklet eklendi", "Added a case and the bike", "", "", .step),
                moment(23.9, "Sana soruldu", "You were asked", "118,80 € ödeyeyim mi?", "Should I pay €118.80?", .asked),
                moment(24.7, "Evet dedin", "You said yes", "", "", .yes),
                moment(26.6, "Bitti", "Done", "Rezervasyon NL-XRQGZ, 118,80 €", "Booking NL-XRQGZ, €118.80", .landed),
            ],
            thoughts: [0.3...1.1, 1.2...2.4, 2.4...3.6, 4.7...5.7, 5.8...6.7, 6.8...7.8, 8.3...10.4, 11.0...12.0, 12.4...13.8, 13.9...14.9, 15.1...16.0, 16.1...18.0, 18.2...19.3, 19.7...20.7, 20.9...21.9, 23.0...23.8, 24.7...26.6],
            steps: 47
        )
    }

    /// As long as the whole driving theory test took on an iPhone.
    private static var exam: Descent {
        let end = 143.1, thoughts = (0..<62).map { number in let at = 2 + Double(number) * 2.27; return at...(at + 1.15) }
        return Descent(
            said: said("Bu sayfadaki teori deneme sınavını benim yerime baştan sona çöz, elli sorunun hepsi, sonra bitir ki puanlansın.", "Do the whole practice theory test on this page for me, all fifty questions, then finish it so that it is marked."),
            moments: [
                moment(0, "Söyledin", "You said it", "", "", .said),
                moment(10.3, "Sınav başladı", "Started the test", "50 soru, 57 dakika süre", "50 questions, 57 minutes", .step),
                moment(37.8, "10 soru cevaplandı", "Answered 10 questions", "", "", .step),
                moment(62.4, "20 soru cevaplandı", "Answered 20 questions", "trafik işaretleri resimden", "road signs from their pictures", .step),
                moment(88.0, "30 soru cevaplandı", "Answered 30 questions", "", "", .step),
                moment(113.6, "40 soru cevaplandı", "Answered 40 questions", "", "", .step),
                moment(138.9, "Sınav bitirildi", "Finished the test", "hiçbiri boş değil", "none left out", .step),
                moment(end, "Bitti", "Done", "50 sorunun 50’si doğru", "50 of 50 right", .landed),
            ],
            thoughts: thoughts, steps: 172
        )
    }

    private static var short: Descent {
        Descent(
            said: said("Yarın 9’daki toplantının yerini söyle", "Where is tomorrow’s meeting at nine"),
            moments: [
                moment(0, "Söyledin", "You said it", "", "", .said),
                moment(0.9, "Takvim açıldı", "Opened Calendar", "", "", .step),
                moment(2.1, "Bitti", "Done", "3. kat, Çınar salonu", "Third floor, room Maple", .landed),
            ],
            thoughts: [0.1...0.8, 1.3...2.0], steps: 3
        )
    }

    private static var failed: Descent {
        Descent(
            said: said("Kütüphaneden aldığım kitabın süresini uzat", "Renew the book I borrowed from the library"),
            moments: [
                moment(0, "Söyledin", "You said it", "", "", .said),
                moment(2.2, "Kütüphanem açıldı", "Opened My Library", "", "", .step),
                moment(5.4, "Kitap bulundu", "Found the book", "son gün yarın", "due tomorrow", .step),
                moment(7.9, "Sana soruldu", "You were asked", "Süresini uzatayım mı?", "Shall I renew it?", .asked),
                moment(11.6, "Hayır dedin", "You said no", "", "", .no),
                moment(12.3, "Olmadı", "It didn’t work out", "Süresi uzatılmadı", "It was not renewed", .failed),
            ],
            thoughts: [0.2...1.3, 2.4...3.5, 4.0...5.2, 6.1...7.4, 11.7...12.2], steps: 9
        )
    }

    /// More words than there is room for, and everything at the end.
    private static var crowded: Descent {
        let more = said("bu satır ayrılan yerden uzun olduğu için küçülür", "this line is longer than the room there is for it")
        let late = (0..<6).map { moment(40 + Double($0) * 0.4, "Çok yakın bir adım \($0 + 1)", "A step very close by \($0 + 1)", more, more, .step) }
        return Descent(
            said: said(
                "Bu çok uzun bir istek: önce mağazada en ucuz çekici, en ucuz penseyi ve en ucuz şerit metreyi bul, sepete koy, misafir olarak sipariş ver, sonra faturanın numarasını notlarıma yaz ve yarın sabah dokuzda bana hatırlat ki kargoyu takip edeyim, unutursam da akşam bir daha söyle.",
                "This is a very long request: find the cheapest hammer, pliers and tape measure in the shop, put them into the basket, order as a guest, then write the number of the invoice into my notes and remind me at nine tomorrow to follow the parcel, and once more in the evening in case I forget."
            ),
            moments: [moment(0, "Söyledin", "You said it", "", "", .said)] + late + [moment(42.6, "Sana soruldu", "You were asked", "75,30 $ ödeyeyim mi?", "Should I pay $75.30?", .asked), moment(43, "Evet dedin", "You said yes", "", "", .yes), moment(43.4, "Bitti", "Done", more, more, .landed)],
            thoughts: [0.5...6, 7...19, 20...39, 40...42], steps: 63
        )
    }

    private static func said(_ turkish: String, _ english: String) -> String { Language.now == .turkish ? turkish : english }

    private static func moment(_ at: Double, _ what: String, _ inEnglish: String, _ more: String, _ moreInEnglish: String, _ kind: Descent.Moment.Kind) -> Descent.Moment {
        Descent.Moment(at: at, what: said(what, inEnglish), more: said(more, moreInEnglish), kind: kind)
    }
}
