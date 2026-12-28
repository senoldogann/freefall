/// How loud the phone is to be.
public enum Loudness: Equatable, Sendable {
    case up, down
    /// From 0 to 100.
    case percent(Int)
}

extension Loudness {
    /// Say how much and nothing that has to be known.
    private static let fillers: Set<String> = ["biraz", "birazcik", "azicik", "iyice", "daha", "cok", "telefonun", "telefonumun", "telefonda", "tekrar", "yeniden"]
    private static let raising = ["ac", "yukselt", "artir", "arttir", "cogalt"]
    private static let lowering = ["kis", "azalt", "dusur", "alcalt"]
    /// What is done to it when somebody says how loud.
    private static let to = ["yap", "getir", "ayarla", "indir", "cikar"] + raising + lowering
    private static let tens = ["on": 10, "yirmi": 20, "otuz": 30, "kirk": 40, "elli": 50, "altmis": 60, "yetmis": 70, "seksen": 80, "doksan": 90, "yuz": 100]
    private static let ones = ["bir": 1, "iki": 2, "uc": 3, "dort": 4, "bes": 5, "alti": 6, "yedi": 7, "sekiz": 8, "dokuz": 9]

    /// "Sesi aç", "telefonun sesini biraz kısar mısın", "sesi yüzde kırk yap". Nil if anything else is said.
    init?(_ all: [Word], isQuestion: Bool) {
        var left = all.filter { !Self.fillers.contains($0.plain) }
        guard let subject = left.firstIndex(where: { ["ses", "sesi", "sesini"].contains($0.plain) && $0.ending == nil }) else { return nil }
        left.remove(at: subject)
        guard let last = left.popLast() else { return nil }
        let isOne = { (stems: [String]) in Verb.is(last.plain, among: stems, isQuestion: isQuestion) }
        let said = left.map(\.plain)
        if said.isEmpty {
            if isOne(["kapat", "sifirla"]) { self = .percent(0) } else if isOne(["fulle"]) { self = .percent(100) } else if isOne(Self.raising) { self = .up } else if isOne(Self.lowering) { self = .down } else { return nil }
            return
        }
        guard isOne(Self.to) else { return nil }
        switch said {
        case ["sonuna", "kadar"] where isOne(Self.raising), ["en", "yuksege"], ["son", "ses"], ["full"]: self = .percent(100)
        case ["yariya"]: self = .percent(50)
        case ["en", "aza"], ["en", "alcaga"], ["en", "dusuge"]: self = .percent(6)
        default:
            guard let percent = Self.percent(left, needsDative: isOne(Self.raising + Self.lowering + ["indir", "cikar"])) else { return nil }
            self = .percent(percent)
        }
    }

    /// "yuzde 40", "%40", "yuzde kirk bes", "yuzde yetmise". With a raising or lowering verb the
    /// percentage is the target only in the dative ("yuzde otuza", "%30'a"); bare, it is how much
    /// to raise or lower by, which is left to the model.
    private static func percent(_ left: [Word], needsDative: Bool) -> Int? {
        let said = left.map(\.plain)
        if needsDative {
            guard let last = left.last else { return nil }
            let dative = ["a", "e", "ya", "ye"].contains(last.ending ?? "")
                || (last.ending == nil && ["ye", "ya", "e", "a"].contains { last.plain.hasSuffix($0) && (tens[String(last.plain.dropLast($0.count))] != nil || ones[String(last.plain.dropLast($0.count))] != nil) })
            guard dative else { return nil }
        }
        let words = said.first == "yuzde" ? Array(said.dropFirst()) : said
        guard let first = words.first, said.first == "yuzde" || first.hasPrefix("%") else { return nil }
        if words.count == 1, let number = Int(first.drop { $0 == "%" }) { return (0...100).contains(number) ? number : nil }
        let bare = { (word: String) in [word] + ["ye", "ya", "e", "a"].filter(word.hasSuffix).map { String(word.dropLast($0.count)) } }
        let value = { (word: String, table: [String: Int]) in bare(word).compactMap { table[$0] }.first }
        switch words.count {
        case 1: return value(first, tens) ?? value(first, ones)
        case 2: return tens[first].flatMap { ten in value(words[1], ones).map { ten + $0 } }.flatMap { $0 < 100 ? $0 : nil }
        default: return nil
        }
    }
}
