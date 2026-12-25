import Foundation

/// Works out what somebody asks for: "15 çarpı 23 kaç", "250'nin yüzde 18'i", "1200'ü 3'e böl", "144'ün karekökü".
enum Sum {
    private enum Sign { case plus, minus, times, by }

    private static let signs: [String: Sign] = [
        "arti": .plus, "+": .plus, "eksi": .minus, "-": .minus, "−": .minus, "–": .minus, "carpi": .times, "kere": .times, "defa": .times, "x": .times, "×": .times, "*": .times,
        "bolu": .by, "/": .by, "÷": .by,
    ]
    /// Ask how much it is and say nothing else.
    private static let asking: Set<String> = ["kac", "kactir", "ne", "kadar", "nedir", "eder", "ediyor", "yapar", "yapiyor", "sonucu", "sonuc", "hesapla", "=", "esittir", "peki"]
    private static let ofIt: Set<String> = ["nin", "nun", "in", "un"]

    /// One of these is in everything that is understood here.
    private static let hints: Set<String> = Set(signs.keys).union(["yuzde", "yarisi", "ceyregi", "karesi", "kupu", "karekoku", "koku", "biri", "ucu", "bol", "carp", "topla", "cikar", "ekle"])

    static func answer(to sentence: String, _ asked: [Word]) -> String? {
        guard sentence.contains(where: "x×*/÷+−–-%".contains) || asked.contains(where: { hints.contains($0.plain) }) else { return nil }
        // "15x23" is one word to whoever splits at spaces
        let spaced = sentence.replacing(/(\d)\s*([x×*\/÷+−–\-])\s*(?=\d)/) { "\($0.1) \($0.2) " }
        let all = words(in: spaced)
        let said = all.filter { !asking.contains($0.plain) }
        // "3-1" is a score and "15/6" a day until somebody asks for more
        let isMeant = said.count < all.count || said.contains { ["arti", "eksi", "carpi", "bolu", "+", "x", "×", "*", "÷"].contains($0.plain) }
        guard said.count > 1 else { return nil }
        switch part(said) ?? told(said) ?? (isMeant ? chain(said) : nil) {
        case nil: return nil
        case .some(nil): return "Sıfıra bölünmez."
        case let .some(value?): return "\(Turkish.amount(value)) eder."
        }
    }

    /// One sign after the other, those for times and by first. The inner nil stands for a division by nought.
    private static func chain(_ said: [Word]) -> Decimal?? {
        guard let first = Amount(at: 0, in: said), first.ending == nil else { return nil }
        var sums = [first.value], at = first.length
        guard at < said.count else { return nil }
        while at < said.count {
            guard let sign = signs[said[at].plain], let next = Amount(at: at + 1, in: said), next.ending == nil else { return nil }
            switch sign {
            case .plus: sums.append(next.value)
            case .minus: sums.append(-next.value)
            case .times: sums[sums.count - 1] *= next.value
            case .by:
                if next.value == 0 { return .some(nil) }
                sums[sums.count - 1] /= next.value
            }
            at += 1 + next.length
        }
        return sums.reduce(0, +)
    }

    /// "250'nin yüzde 18'i", "80'in yarısı", "144'ün karekökü", "yüzün üçte biri"
    private static func part(_ said: [Word]) -> Decimal?? {
        guard let whole = Amount(at: 0, in: said), let ending = whole.ending, ofIt.contains(ending) else { return nil }
        let rest = Array(said.dropFirst(whole.length))
        if rest.first?.plain == "yuzde", let share = Amount(at: 1, in: rest), share.length == rest.count - 1, isIts(share.ending) { return whole.value * share.value / 100 }
        if let first = rest.first, first.plain.hasPrefix("%"), rest.count == 1, let share = Decimal(string: String(first.plain.dropFirst()).replacing(",", with: ".")) { return whole.value * share / 100 }
        switch rest.map(\.plain) {
        case ["yarisi"]: return whole.value / 2
        case ["ceyregi"]: return whole.value / 4
        case ["karesi"]: return whole.value * whole.value
        case ["kupu"]: return whole.value * whole.value * whole.value
        case ["karekoku"], ["kare", "koku"]: return whole.value < 0 ? nil : Decimal(string: "\(NSDecimalNumber(decimal: whole.value).doubleValue.squareRoot())")
        default: break
        }
        // "üçte biri", "dörtte üçü"
        guard let below = Amount(at: 0, in: rest), ["te", "ta", "de", "da"].contains(below.ending), below.value != 0, let above = Amount(at: below.length, in: rest), below.length + above.length == rest.count, isIts(above.ending) else { return nil }
        return whole.value * above.value / below.value
    }

    private static func isIts(_ ending: String?) -> Bool { ending.map(["i", "u", "si", "su"].contains) ?? false }

    /// "1200'ü 3'e böl", "15 ile 23'ü çarp", "1000'den 375'i çıkar", "80'e 20 ekle"
    private static func told(_ said: [Word]) -> Decimal?? {
        guard let verb = said.last?.plain, let one = Amount(at: 0, in: said) else { return nil }
        let with = one.length < said.count && ["ile", "ve"].contains(said[one.length].plain) ? 1 : 0
        guard let other = Amount(at: one.length + with, in: said), one.length + with + other.length == said.count - 1 else { return nil }
        let isIt = { (amount: Amount) in ["i", "u", "yi", "yu"].contains(amount.ending) }
        let isTo = { (amount: Amount) in ["e", "a", "ye", "ya"].contains(amount.ending) }
        let isFrom = { (amount: Amount) in ["den", "dan", "ten", "tan"].contains(amount.ending) }
        let isPair = isIt(other) && (with == 1 && one.ending == nil || ["le", "la", "yle", "yla"].contains(one.ending))
        switch verb {
        case "carp" where isPair, "carp" where isIt(one) && ["le", "la", "yle", "yla"].contains(other.ending): return one.value * other.value
        case "topla" where isPair, "ekle" where isTo(one) && (other.ending == nil || isIt(other)): return one.value + other.value
        case "cikar" where isFrom(one) && (other.ending == nil || isIt(other)): return one.value - other.value
        case "bol" where isIt(one) && isTo(other): return other.value == 0 ? .some(nil) : one.value / other.value
        default: return nil
        }
    }
}
