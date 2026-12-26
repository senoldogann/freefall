import Foundation

/// Money in one currency that is to be told in another: "100 dolar kaç lira", "euro ne kadar".
public struct Exchange: Equatable, Sendable {
    /// Those of which the European Central Bank tells the rate and that people here ask for.
    public enum Currency: String, Equatable, Sendable, CaseIterable {
        case euro = "EUR", dollar = "USD", lira = "TRY", pound = "GBP", franc = "CHF", yen = "JPY", yuan = "CNY"
        case swedish = "SEK", norwegian = "NOK", danish = "DKK", canadian = "CAD", australian = "AUD"

        public var name: String {
            switch self {
            case .euro: "euro"
            case .dollar: "dolar"
            case .lira: "lira"
            case .pound: "sterlin"
            case .franc: "İsviçre frangı"
            case .yen: "yen"
            case .yuan: "yuan"
            case .swedish: "İsveç kronu"
            case .norwegian: "Norveç kronu"
            case .danish: "Danimarka kronu"
            case .canadian: "Kanada doları"
            case .australian: "Avustralya doları"
            }
        }

        /// How it stands behind a price. The voice says "lira" and "kuruş" for these.
        fileprivate var sign: String {
            switch self {
            case .euro: "€"
            case .dollar: "$"
            case .lira: "TL"
            case .pound: "£"
            default: name
            }
        }

        /// Without Turkish letters.
        fileprivate var said: [String] {
            switch self {
            case .euro: ["euro", "avro", "eur"]
            case .dollar: ["dolar", "amerikan dolari", "abd dolari", "usd"]
            case .lira: ["lira", "tl", "turk lirasi", "try"]
            case .pound: ["sterlin", "pound", "paund", "ingiliz sterlini", "gbp"]
            case .franc: ["frank", "frang", "isvicre frangi", "chf"]
            case .yen: ["yen", "japon yeni", "jpy"]
            case .yuan: ["yuan", "cin yuani", "cny"]
            case .swedish: ["isvec kronu", "sek"]
            case .norwegian: ["norvec kronu", "nok"]
            case .danish: ["danimarka kronu", "dkk"]
            case .canadian: ["kanada dolari", "cad"]
            case .australian: ["avustralya dolari", "aud"]
            }
        }
    }

    public let amount: Decimal
    public let from: Currency
    public let into: Currency

    public init(amount: Decimal, from: Currency, into: Currency) {
        self.amount = amount
        self.from = from
        self.into = into
    }

    /// `rates` tells how much of each currency one euro is.
    public func answer(rates: [Currency: Decimal], of day: String) -> String? {
        let rate = { (currency: Currency) in currency == .euro ? 1 : rates[currency] }
        guard let from = rate(from), let into = rate(into), from > 0 else { return nil }
        var price = amount * into / from, whole = Decimal(), exact = Decimal()
        NSDecimalRound(&exact, &price, 2, .plain)
        NSDecimalRound(&whole, &exact, 0, .plain)
        // a lira is 0,0181 euro and not 0,02
        let isSmall = abs(price) < 1
        let value = isSmall ? Turkish.amount(price) : exact.formatted(.number.locale(Locale(identifier: "tr_TR")).precision(.fractionLength(exact == whole ? 0 : 2)))
        return "\(Turkish.amount(amount)) \(self.from.name), \(day) kuruyla \(value) \(self.into.sign)."
    }
}

extension Exchange {
    private static let asking: Set<String> = ["eder", "ediyor", "yapar", "yapiyor", "oldu", "olur", "su", "an", "bugun", "simdi", "peki"]
    private static let signs = ["$": "dolar", "€": "euro", "₺": "lira", "£": "sterlin"]
    private static let it = ["", "yi", "yu", "i", "u"], to = ["ye", "ya", "e", "a", "na", "ne"]

    /// Nil if anything else is said.
    init?(_ sentence: String, _ all: [Word]) {
        guard all.contains(where: { ["kac", "ne", "kur", "kuru", "cevir", "donustur"].contains($0.plain) }) else { return nil }
        // "100$" and "€50" are one word to whoever splits at spaces
        let spaced = sentence.replacing(/([$€₺£])\s?(\d[\d.,]*)/) { "\($0.2) \(Self.signs[String($0.1)] ?? "") " }.replacing(/[$€₺£]/) { " \(Self.signs[String($0.0)] ?? "") " }
        let said = words(in: spaced).filter { !Self.asking.contains($0.plain) }
        let amount = Amount(at: 0, in: said)
        var rest = said.dropFirst(amount?.length ?? 0).map(\.plain)
        if let ending = amount?.ending { rest.insert(ending, at: 0) }
        let value = amount?.value ?? 1
        // "100 doları liraya çevir"
        if rest.count > 2, let turn = rest.last, ["cevir", "donustur"].contains(turn) {
            for cut in 1..<rest.count - 1 {
                if let from = Self.currency(rest[..<cut], endings: Self.it), let into = Self.currency(rest[cut..<rest.count - 1], endings: Self.to), from != into {
                    self.init(amount: value, from: from, into: into)
                    return
                }
            }
            return nil
        }
        guard let how = rest.firstIndex(where: { ["kac", "ne", "kuru", "kur"].contains($0) }), let from = Self.currency(rest[..<how], endings: [""]) else { return nil }
        let asked = Array(rest[how...])
        // "dolar ne kadar" is about lira
        if [["kac"], ["kac", "para"], ["ne", "kadar"], ["kuru"], ["kuru", "ne"], ["kuru", "kac"], ["kuru", "ne", "kadar"], ["kuru", "nedir"], ["kur", "ne"]].contains(asked), from != .lira {
            self.init(amount: value, from: from, into: .lira)
        } else if asked.first == "kac", let into = Self.currency(asked.dropFirst(), endings: [""]), from != into {
            self.init(amount: value, from: from, into: into)
        } else {
            return nil
        }
    }

    private static func currency(_ said: some Collection<String>, endings: [String]) -> Currency? {
        let text = said.joined(separator: " ")
        return endings.lazy.compactMap { ending in
            text.hasSuffix(ending) ? Currency.allCases.first { $0.said.contains(String(text.dropLast(ending.count))) } : nil
        }.first
    }
}
