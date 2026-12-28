import Testing
@testable import Reflex

@Test func sentencesThatEndClosed() {
    let closed = [
        "yarın hava nasıl", "maç saat kaçta", "bunu kim yazdı", "eve geliyorum", "yarın erken kalkacağım",
        "bu işi yaparım", "kapıyı aç", "ışığı kapat", "mesajı gönder", "listeyi oku",
        "şarkıyı çal", "alarmı kur", "bana hatırlat", "bunu yazsana", "hazır mısın",
        "bu doğru mu", "evde kimse var", "süt yok", "bu yanlış değil", "kahve istiyorum",
        "yarın yağmur yağacak", "o çoktan geldi", "biz de geliyoruz", "sen de gelecek misin", "nüfus ne kadar",
        "en yakın eczane nerede", "bu kitabın yazarı kim", "toplantı ne zaman", "bunlardan hangisi", "faiz açıklandı mı",
    ]
    #expect(closed.count == 30)
    for sentence in closed { #expect(Closing.of(sentence) == .closed, "\(sentence)") }
}

@Test func sentencesThatGoOn() {
    let open = [
        "yarın hava nasıl ama", "eve gidiyorum ve", "Ali'ye", "Londra'da", "evden",
        "kitabı", "onu", "benim", "Ali'nin", "yarın",
        "bugün", "hangi", "gelirken", "gelip", "koşarak",
        "gelince", "gelmeden", "bir", "şey", "yani",
        "eee", "en yakın", "saat yediye", "okula", "evde",
        "mesajı", "senin", "çünkü", "bir de", "şimdi",
    ]
    #expect(open.count == 30)
    for sentence in open { #expect(Closing.of(sentence) == .open, "\(sentence)") }
}

@Test func sentencesNobodyCanTell() {
    let unknown = [
        "Roma", "toplantı", "telefon", "kitap", "şehir",
        "pazar", "nehir", "masa", "pencere", "araba",
        "köprü", "defter", "kalem", "saat", "gün",
        "hafta", "yıl", "para", "su", "ekmek",
        "5 kilo", "3 litre", "10 metre", "2 saat", "50 lira",
        "John", "Berlin", "müzik", "resim", "renk",
    ]
    #expect(unknown.count == 30)
    for sentence in unknown { #expect(Closing.of(sentence) == .unknown, "\(sentence)") }
}

@Test func aNounEndingInSanaIsNoRequest() {
    #expect(Closing.of("insana") == .unknown)
    #expect(Closing.of("bunu yazsana") == .closed)
}

@Test func whatTheyDoIsNoPlural() {
    for sentence in ["eve geliyorlar", "yarın gelecekler", "eve geldiler", "çoktan gitmişler"] { #expect(Closing.of(sentence) == .closed, "\(sentence)") }
    for sentence in ["eczaneler", "günler", "kediler", "partiler"] { #expect(Closing.of(sentence) == .unknown, "\(sentence)") }
}
