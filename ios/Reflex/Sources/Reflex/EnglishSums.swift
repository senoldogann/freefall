import Foundation

/// Works out what somebody asks for: "what's 15 times 23", "18 percent of 250", "square root of 144".
enum EnglishSum {
    private enum Sign { case plus, minus, times, by }

    private static let signs: [(said: [String], sign: Sign, isWord: Bool)] = [
        (["plus"], .plus, true), (["+"], .plus, true), (["minus"], .minus, true), (["-"], .minus, false), (["−"], .minus, false),
        (["times"], .times, true), (["multiplied", "by"], .times, true), (["x"], .times, true), (["×"], .times, true), (["*"], .times, true),
        (["divided", "by"], .by, true), (["÷"], .by, true), (["/"], .by, false),
    ]
    private static let asking = [["what", "is"], ["whats"], ["how", "much", "is"], ["calculate"], ["work", "out"]]

    static func answer(to words: [String]) -> String? {
        var rest = words[...]
        let isAsked = asking.first { rest.starts(with: $0) }.map { rest = rest.dropFirst($0.count) } != nil
        if rest.last == "=" { rest = rest.dropLast() }
        let said = Array(rest)
        switch part(said) ?? chain(said, isAsked: isAsked) {
        case nil: return nil
        case .some(nil): return "You can't divide by zero."
        case let .some(value?): return "That's \(EnglishNumber.written(value))."
        }
    }

    /// One sign after the other, those for times and by first. The inner nil stands for a division by nought.
    private static func chain(_ said: [String], isAsked: Bool) -> Decimal?? {
        guard let first = EnglishNumber.amount(0, said) else { return nil }
        var sums = [first.value], at = first.length, isNought = false, hasWord = false
        guard at < said.count else { return nil }
        while at < said.count {
            guard let found = signs.first(where: { said[at...].starts(with: $0.said) }), let next = EnglishNumber.amount(at + found.said.count, said) else { return nil }
            hasWord = hasWord || found.isWord
            switch found.sign {
            case .plus: sums.append(next.value)
            case .minus: sums.append(-next.value)
            case .times: sums[sums.count - 1] *= next.value
            case .by:
                if next.value == 0 { isNought = true } else { sums[sums.count - 1] /= next.value }
            }
            at += found.said.count + next.length
        }
        // "3-1" is a score and "15/6" a day until somebody asks for more
        guard isAsked || hasWord else { return nil }
        return isNought ? .some(nil) : sums.reduce(0, +)
    }

    /// "18 percent of 250", "half of 80", "12 squared", "the square root of 144"
    private static func part(_ said: [String]) -> Decimal?? {
        let number = { (start: Int) -> Decimal? in EnglishNumber.amount(start, said).flatMap { start + $0.length == said.count ? $0.value : nil } }
        for (opening, share) in [(["half", "of"], Decimal(string: "0.5")!), (["a", "quarter", "of"], Decimal(string: "0.25")!)] where said.starts(with: opening) {
            return number(opening.count).map { $0 * share }
        }
        let root = said.first == "the" ? Array(said.dropFirst()) : said
        if root.starts(with: ["square", "root", "of"]) {
            return number(said.count - root.count + 3).flatMap { $0 < 0 ? nil : Decimal(string: "\(NSDecimalNumber(decimal: $0).doubleValue.squareRoot())") }
        }
        guard let first = EnglishNumber.amount(0, said) else { return nil }
        let rest = Array(said.dropFirst(first.length))
        if rest == ["squared"] { return first.value * first.value }
        if rest == ["cubed"] { return first.value * first.value * first.value }
        guard rest.starts(with: ["percent", "of"]) else { return nil }
        return number(first.length + 2).map { $0 * first.value / 100 }
    }
}

/// Says a length, weight or whatever else can be measured in another unit: "what's 5 miles in kilometers". Gallons, pints, cups and
/// tons are not the same in Britain and America, and a model may ask which is meant.
enum EnglishMeasure {
    private enum Kind { case length, mass, volume, area, time, heat }

    private struct Unit {
        let kind: Kind
        /// How the answer calls one of them, and more than one.
        let one: String, many: String
        /// How many of the basic unit of its kind it is, and where its scale begins. Only heat does not begin at nought.
        let size: Decimal
        let start: Decimal
        let said: [String]
    }

    private static let all: [Unit] = {
        let unit = { (kind: Kind, one: String, many: String, size: String, said: [String]) in
            Unit(kind: kind, one: one, many: many, size: Decimal(string: size)!, start: 0, said: [one, many] + said)
        }
        let heat = { (name: String, size: String, start: String, said: [String]) in
            Unit(kind: .heat, one: name, many: name, size: Decimal(string: size)!, start: Decimal(string: start)!, said: said)
        }
        return [
            unit(.length, "millimeter", "millimeters", "0.001", ["millimetre", "millimetres", "mm"]), unit(.length, "centimeter", "centimeters", "0.01", ["centimetre", "centimetres", "cm"]),
            unit(.length, "meter", "meters", "1", ["metre", "metres", "m"]), unit(.length, "kilometer", "kilometers", "1000", ["kilometre", "kilometres", "km", "kms"]),
            unit(.length, "inch", "inches", "0.0254", []), unit(.length, "foot", "feet", "0.3048", ["ft"]), unit(.length, "yard", "yards", "0.9144", []),
            unit(.length, "mile", "miles", "1609.344", []), unit(.length, "nautical mile", "nautical miles", "1852", []),
            unit(.mass, "milligram", "milligrams", "0.001", ["mg"]), unit(.mass, "gram", "grams", "1", ["g"]), unit(.mass, "kilogram", "kilograms", "1000", ["kilo", "kilos", "kg", "kgs"]),
            unit(.mass, "tonne", "tonnes", "1000000", []), unit(.mass, "ounce", "ounces", "28.349523125", ["oz"]), unit(.mass, "pound", "pounds", "453.59237", ["lb", "lbs"]),
            unit(.volume, "milliliter", "milliliters", "0.001", ["millilitre", "millilitres", "ml"]), unit(.volume, "liter", "liters", "1", ["litre", "litres", "l"]),
            unit(.area, "square meter", "square meters", "1", ["square metre", "square metres"]), unit(.area, "square foot", "square feet", "0.09290304", []),
            unit(.area, "hectare", "hectares", "10000", []), unit(.area, "acre", "acres", "4046.8564224", []), unit(.area, "square kilometer", "square kilometers", "1000000", ["square kilometre", "square kilometres"]),
            unit(.time, "second", "seconds", "1", []), unit(.time, "minute", "minutes", "60", []), unit(.time, "hour", "hours", "3600", []),
            unit(.time, "day", "days", "86400", []), unit(.time, "week", "weeks", "604800", []),
            heat("degrees Celsius", "1", "0", ["celsius", "degrees celsius", "centigrade", "degrees centigrade"]),
            heat("degrees Fahrenheit", "0.55555555555555555555", "-32", ["fahrenheit", "degrees fahrenheit"]),
            heat("kelvin", "1", "-273.15", ["kelvin"]),
        ]
    }()

    private static let asking = [["what", "is"], ["whats"], ["how", "much", "is"], ["convert"]]

    static func answer(to words: [String]) -> String? {
        if words.starts(with: ["how", "many"]) {
            // "how many meters are in a mile", "how many minutes is 3 hours"
            let rest = Array(words.dropFirst(2))
            guard let verb = rest.firstIndex(where: { ["is", "are", "in"].contains($0) }), let into = unit(rest[..<verb]) else { return nil }
            var from = rest[(verb + 1)...]
            while let first = from.first, ["in", "there"].contains(first) { from = from.dropFirst() }
            return converted(Array(from), into)
        }
        var rest = words[...]
        if let opening = asking.first(where: { rest.starts(with: $0) }) { rest = rest.dropFirst(opening.count) }
        let said = Array(rest)
        guard let how = said.lastIndex(where: { ["in", "into", "to"].contains($0) }), let into = unit(said[(how + 1)...]) else { return nil }
        return converted(Array(said[..<how]), into)
    }

    private static func unit(_ said: ArraySlice<String>) -> Unit? {
        let text = said.joined(separator: " ")
        return all.first { $0.said.contains(text) }
    }

    /// `said` is an amount with its unit.
    private static func converted(_ said: [String], _ into: Unit) -> String? {
        guard let amount = EnglishNumber.amount(0, said), let from = unit(said.dropFirst(amount.length)), from.kind == into.kind, from.one != into.one else { return nil }
        let value = (amount.value + from.start) * from.size / into.size - into.start
        let name = { (number: Decimal, unit: Unit) in "\(EnglishNumber.written(number)) \(EnglishNumber.written(number) == "1" ? unit.one : unit.many)" }
        return "\(name(amount.value, from)) is \(name(value, into))."
    }
}

extension Exchange {
    private static let currencies: [(Currency, one: String, many: String, said: [String])] = [
        (.euro, "euro", "euros", ["eur"]), (.dollar, "US dollar", "US dollars", ["dollar", "dollars", "usd", "american dollar", "american dollars"]),
        (.lira, "Turkish lira", "Turkish lira", ["lira", "liras", "turkish liras", "tl", "try"]), (.pound, "British pound", "British pounds", ["pound", "pounds", "pound sterling", "pounds sterling", "sterling", "gbp"]),
        (.franc, "Swiss franc", "Swiss francs", ["franc", "francs", "chf"]), (.yen, "yen", "yen", ["japanese yen", "jpy"]), (.yuan, "yuan", "yuan", ["chinese yuan", "cny"]),
        (.swedish, "Swedish krona", "Swedish kronor", ["sek"]), (.norwegian, "Norwegian krone", "Norwegian kroner", ["nok"]), (.danish, "Danish krone", "Danish kroner", ["dkk"]),
        (.canadian, "Canadian dollar", "Canadian dollars", ["cad"]), (.australian, "Australian dollar", "Australian dollars", ["aud"]),
    ]

    private static func currency(_ said: ArraySlice<String>) -> Currency? {
        let text = said.joined(separator: " ")
        return currencies.first { $0.one.lowercased() == text || $0.many.lowercased() == text || $0.said.contains(text) }?.0
    }

    /// "how much is 100 dollars in euros", "how many yen is 15 euros". Both have to be said: what he is paid in nobody knows.
    init?(english words: [String]) {
        var amountAndFrom: ArraySlice<String>, into: Currency?
        if words.starts(with: ["how", "many"]) {
            let rest = words.dropFirst(2)
            guard let verb = rest.firstIndex(where: { ["is", "are", "in"].contains($0) }) else { return nil }
            into = Self.currency(rest[rest.startIndex..<verb])
            amountAndFrom = rest[(verb + 1)...]
        } else {
            var rest = words[...]
            if let opening = [["what", "is"], ["whats"], ["how", "much", "is"], ["convert"], ["change"]].first(where: { rest.starts(with: $0) }) { rest = rest.dropFirst(opening.count) }
            guard let how = rest.lastIndex(where: { ["in", "into", "to"].contains($0) }) else { return nil }
            into = Self.currency(rest[(how + 1)...])
            amountAndFrom = rest[rest.startIndex..<how]
        }
        let said = Array(amountAndFrom)
        guard let into, let amount = EnglishNumber.amount(0, said), let from = Self.currency(said.dropFirst(amount.length)), from != into else { return nil }
        self.init(amount: amount.value, from: from, into: into)
    }

    /// `answer` in English: `rates` tells how much of each currency one euro is.
    public func englishAnswer(rates: [Currency: Decimal], of day: String) -> String? {
        let rate = { (currency: Currency) in currency == .euro ? 1 : rates[currency] }
        guard let fromRate = rate(from), let intoRate = rate(into), fromRate > 0 else { return nil }
        let price = amount * intoRate / fromRate
        let name = { (number: String, currency: Currency) -> String in
            let names = Self.currencies.first { $0.0 == currency }
            return "\(number) \((number == "1" ? names?.one : names?.many) ?? currency.rawValue)"
        }
        return "\(name(EnglishNumber.written(amount), from)) is \(name(EnglishNumber.written(price), into)) at the rate of \(day)."
    }
}

extension Chance {
    private static let tossed = EnglishPattern("(?:flip|toss|throw) a coin|heads or tails")
    private static let rolled = EnglishPattern("(?:roll|throw) (?:a die|a dice|one die|one dice|the die|the dice|dice)")
    private static let openings = [["pick"], ["choose"], ["give", "me"], []]

    /// "flip a coin", "roll a die", "pick a number between 1 and 10"
    init?(english words: [String]) {
        let text = words.joined(separator: " ")
        if Self.tossed.match(text) != nil {
            self = .coin
            return
        }
        if Self.rolled.match(text) != nil {
            self = .dice
            return
        }
        var rest = words[...]
        if let opening = Self.openings.first(where: { rest.starts(with: $0) }) { rest = rest.dropFirst(opening.count) }
        while let first = rest.first, ["a", "random", "number"].contains(first) {
            rest = rest.dropFirst()
            if first == "number" { break }
        }
        guard words.contains("number"), let way = rest.first, ["between", "from"].contains(way) else { return nil }
        let said = Array(rest.dropFirst())
        guard let low = EnglishNumber.amount(0, said), said.count > low.length, ["and", "to"].contains(said[low.length]),
              let high = EnglishNumber.amount(low.length + 1, said), low.length + 1 + high.length == said.count,
              let from = Int("\(low.value)"), let to = Int("\(high.value)"), from < to else { return nil }
        self = .number(from...to)
    }
}

extension Loudness {
    private static let thing = "\(EnglishPattern.own)(?:volume|sound)"
    private static let little = "(?: (?:a bit|a little|a touch|a notch|slightly|a wee bit|a tiny bit|a little bit|a bit more|a little more))?"
    /// "turn it up" is the volume, as "sesi" is in Turkish. "turn the heating up" names something else.
    private static let raise = EnglishPattern(
        "(?:(?:thats|its) (?:(?:far|way|much) )?too quiet )?(?:(?:turn|crank|bring|put|pump) up \(thing)|(?:turn|crank|bring|put) \(thing) up|(?:turn|crank) it up|\(thing) up|make (?:it|\(thing))\(little) louder|(?:raise|increase) \(thing))\(little)"
    )
    private static let lower = EnglishPattern(
        "(?:(?:thats|its) (?:(?:far|way|much) )?too loud )?(?:(?:turn|bring|put|knock) down \(thing)|(?:turn|bring|put|knock) \(thing) down|(?:turn|crank) it down|\(thing) down|make (?:it|\(thing))\(little) (?:quieter|softer)|(?:lower|decrease|reduce) \(thing))\(little)"
    )
    private static let mute = EnglishPattern("mute \(thing)|kill \(thing)|turn off \(thing)|turn \(thing) off")
    private static let full = EnglishPattern("(?:full|max|maximum) volume|(?:(?:set|turn|put|crank) )?\(thing)(?: all the way up| to (?:max|maximum|full))")
    private static let half = EnglishPattern("(?:(?:set|turn|put) )?\(thing) (?:to|at|on) half")
    private static let levels = [
        "(?:(?:set|turn|put) )?\(thing)(?: up| down)? (?:to|at|on) (?<level>[a-z0-9 ]+?)(?: percent)?",
        "(?:(?:set|put) )?\(thing) (?<level>[a-z0-9 ]+?) percent",
    ].map(EnglishPattern.init)

    /// "turn the volume up", "set the volume to 40 percent", "mute the sound". By how much it is to go up is for a model.
    init?(english text: String) {
        if Self.raise.match(text) != nil {
            self = .up
        } else if Self.lower.match(text) != nil {
            self = .down
        } else if Self.mute.match(text) != nil {
            self = .percent(0)
        } else if Self.full.match(text) != nil {
            self = .percent(100)
        } else if Self.half.match(text) != nil {
            self = .percent(50)
        } else if let level = Self.levels.lazy.compactMap({ $0.match(text)?["level"] }).first {
            // "to 5" may be step five of ten
            let isPercent = text.hasSuffix(" percent")
            let words = level.split(separator: " ").map(String.init)
            guard let number = EnglishNumber.amount(0, words), number.length == words.count, let percent = Int("\(number.value)"), (0...100).contains(percent), isPercent || percent > 10 || percent == 0 else { return nil }
            self = .percent(percent)
        } else {
            return nil
        }
    }
}
