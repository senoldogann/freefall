/// How the words so far end: whether more is surely coming, surely not, or nobody can tell.
/// Counted in his own use before any pause is shortened for it; nothing waits on this yet.
public enum Closing: String, Sendable {
    case closed
    case open
    case unknown

    public static func of(_ sentence: String) -> Closing {
        let said = words(in: sentence)
        guard let last = said.last else { return .unknown }
        let word = last.plain
        // "5 kilo" says how much of something unnamed
        if units.contains(word) { return .unknown }
        // a plural is a noun, unless it can only be a verb: "eczaneler" and "günler", but "geliyorlar"
        if word.hasSuffix("lar") || word.hasSuffix("ler") { return !notVerbs.contains(word) && theyEndings.contains { word.count > $0.count && word.hasSuffix($0) } ? .closed : .unknown }
        // "toplantı yarın" is complete; "yarın" alone, "en yakın" are not
        if ["yarin", "bugun", "yakin", "ucuz"].contains(word) { return said.count > 1 && said.dropLast().last?.plain != "en" ? .closed : .open }
        if openWords.contains(word) { return .open }
        if questionWords.contains(word) || ["zaman", "kadar"].contains(word) && said.dropLast().last?.plain == "ne" { return .closed }
        if particles.contains(word) || settled.contains(word) || imperatives.contains(word) { return .closed }
        if word.count > 5, word.hasSuffix("sana") || word.hasSuffix("sene") { return .closed }
        // a case ending after an apostrophe: Ali'ye, Londra'da, Ali'nin — the sentence goes on
        if let ending = last.ending, caseEndings.contains(ending) { return .open }
        if openEndings.contains(where: { word.count > $0.count && word.hasSuffix($0) }) { return .open }
        if notVerbs.contains(word) { return .unknown }
        if verbEndings.contains(where: { word.count > $0.count && word.hasSuffix($0) }) { return .closed }
        if ["dogrudur", "budur", "odur", "kimdir", "nedir"].contains(word) { return .closed }
        if caseSuffixes.contains(where: { word.count > $0.count && word.hasSuffix($0) }) { return .open }
        if datives.contains(word) { return .open }
        return .unknown
    }

    /// Conjunctions, fillers and words that wait for what they belong to.
    private static let openWords: Set<String> = [
        "ve", "ama", "fakat", "cunku", "veya", "ya", "ki", "diye", "sonra", "once", "ise", "de", "da",
        "bir", "sey", "yani", "iste", "eee", "ee", "hangi", "yarin", "bugun", "simdi", "aksam", "sabah",
        "yakin", "ucuz", "benim", "senin", "onun", "bizim", "sizin", "onlarin", "onu", "bunu", "sunu", "bana", "sana",
    ]
    /// A question word last needs no verb after it.
    private static let questionWords: Set<String> = ["kac", "nasil", "nerede", "kim", "hangisi", "kacta", "kaca", "neden", "nicin", "niye", "ne"]
    /// mı/mi/mu/mü with its person, last.
    private static let particles: Set<String> = [
        "mi", "mu", "misin", "musun", "miyim", "muyum", "miyiz", "muyuz", "misiniz", "musunuz", "miydi", "muydu", "midir", "mudur",
    ]
    private static let settled: Set<String> = [
        "var", "yok", "degil", "lazim", "gerek", "olabilir",
        "istiyorum", "istiyorsun", "istiyor", "istiyoruz", "isterim", "istersin", "ister", "isteriz",
    ]
    private static let imperatives: Set<String> = [
        "ac", "kapat", "yaz", "gonder", "oku", "cal", "ara", "baslat", "durdur", "ekle", "sil",
        "hatirlat", "kur", "soyle", "goster", "gel", "git", "bak", "dinle", "bekle", "hadi",
        "acin", "kapatin", "yazin", "gonderin", "okuyun", "calin", "arayin", "baslatin", "ekleyin", "silin",
    ]
    private static let caseEndings: Set<String> = [
        "ye", "ya", "e", "a", "de", "da", "te", "ta", "den", "dan", "ten", "tan", "yi", "yu", "i", "u", "nin", "nun",
    ]
    /// Verb forms that wait for the main verb, and the genitive.
    private static let openEndings = ["ken", "erek", "arak", "ince", "inca", "unce", "unca", "meden", "madan", "nin", "nun", "ip", "up"]
    /// Conjugated endings: -iyor, -di, -ecek, -miş, -meli and the aorist, with their persons.
    private static let verbEndings = [
        "iyorum", "iyorsun", "iyor", "iyoruz", "iyorsunuz", "iyorlar",
        "uyorum", "uyorsun", "uyor", "uyoruz", "uyorsunuz", "uyorlar",
        "dim", "din", "di", "dik", "diniz", "diler", "tim", "tin", "ti", "tik", "tiniz", "tiler",
        "acagim", "acaksin", "acak", "acagiz", "acaksiniz", "acaklar",
        "ecegim", "eceksin", "ecek", "ecegiz", "eceksiniz", "ecekler",
        "misim", "missin", "mis", "misiz", "missiniz", "misler",
        "musum", "mussun", "mus", "musuz", "mussunuz", "muslar",
        "maliyim", "malisin", "mali", "maliyiz", "malisiniz", "malilar",
        "meliyim", "melisin", "meli", "meliyiz", "melisiniz", "meliler",
        "arim", "arsin", "ar", "ariz", "arsiniz", "arlar",
        "erim", "ersin", "er", "eriz", "ersiniz", "erler",
        "irim", "irsin", "ir", "iriz", "irsiniz", "irler",
        "urum", "ursun", "ur", "uruz", "ursunuz", "urlar",
    ]
    /// What they do, where no noun ends like that. "Gelirler" may be either.
    private static let theyEndings = ["iyorlar", "uyorlar", "diler", "tiler", "acaklar", "ecekler", "misler", "muslar", "malilar", "meliler"]
    /// Nouns that merely end like a verb.
    private static let notVerbs: Set<String> = ["kediler", "partiler", "yemisler", "sehir", "nehir", "pazar", "hazir", "sifir", "kedi", "cadir", "yorum", "defter", "toplanti", "kopru", "su", "her", "neler", "haber", "bilgisayar", "anahtar", "alti", "yedi", "insana"]
    /// Locative, ablative, accusative and the dative in -ye/-ya, without an apostrophe.
    private static let caseSuffixes = ["den", "dan", "ten", "tan", "de", "da", "te", "ta", "ye", "ya", "i", "u"]
    private static let datives: Set<String> = ["eve", "okula", "buraya", "oraya", "suraya", "nereye"]
    private static let units: Set<String> = [
        "kilo", "litre", "metre", "santimetre", "gram", "lira", "euro", "dolar", "saat", "dakika", "gun", "hafta", "ay", "yil",
    ]
}
