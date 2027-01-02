import Foundation
import RegexBuilder

/// Something in an answer that is looked for before it is read: a time, a day, a temperature, an amount, a distance.
struct Measure: Hashable, Sendable {
    enum Kind: Hashable, Sendable { case time, day, temperature, amount, distance, step }

    let kind: Kind
    /// "Yarın" of "Yarın 09.30'da".
    let before: String
    let number: String
    /// The unit or the ending, with the space before it if there is one: " TL", "°", "'da".
    let after: String

    var text: String { (before.isEmpty ? "" : before + " ") + number + after }

    /// What a text is if it is nothing but a measure.
    static func whole(_ text: String) -> Measure? {
        guard let first = text.first, hasDigit(text) else { return nil }
        if Language.now == .english { return wholeInEnglish(text) }
        // a pattern is only tried if the first letter may begin it: trying all of them on every group of words took most of the time
        let isNumber = first.isNumber
        if isNumber || signs.contains(first) {
            for (kind, pattern) in units {
                if let match = text.wholeMatch(of: pattern) { return Measure(kind: kind, before: "", number: String(match.1), after: String(match.2)) }
            }
        }
        if "%₺€$£".contains(first), let match = text.wholeMatch(of: portion) { return Measure(kind: .amount, before: "", number: String(match.1), after: "") }
        if "Yy".contains(first), let match = text.wholeMatch(of: percent) { return Measure(kind: .amount, before: String(match.1), number: String(match.2), after: "") }
        if isNumber || dayInitials.contains(first), let match = text.wholeMatch(of: clock) { return Measure(kind: .time, before: (match.1 ?? "").trimmingCharacters(in: .whitespaces), number: String(match.2), after: String(match.3 ?? "")) }
        if isNumber, let match = text.wholeMatch(of: day) { return Measure(kind: .day, before: "", number: String(match.1), after: String(match.2)) }
        return nil
    }

    private static let signs = "-−–+"
    /// The first letters of `dayWord` and of `englishDayWord`. A word that is added there has to be able to begin a measure here.
    private static let dayInitials = "SsHhBbYyDdAaÖöGgPpÇçCc", englishDayInitials = "AaOoTtYyEeMWFSJND"

    /// Every pattern wants a digit, and most of what is asked about has none.
    private static func hasDigit(_ text: String) -> Bool {
        text.unicodeScalars.contains { $0.isASCII ? ("0"..."9").contains($0) : $0.properties.numericType != nil }
    }

    static let englishPortion = Pattern(/([$€£]\s?\d+(?:[.,]\d+)*)/)

    private static func wholeInEnglish(_ text: String) -> Measure? {
        guard let first = text.first else { return nil }
        let isNumber = first.isNumber
        if isNumber || signs.contains(first) {
            for (kind, pattern) in englishUnits {
                if let match = text.wholeMatch(of: pattern) { return Measure(kind: kind, before: "", number: String(match.1), after: String(match.2)) }
            }
        }
        if "$€£".contains(first), let match = englishPortion.wholeMatch(text) { return Measure(kind: .amount, before: "", number: String(match.1), after: "") }
        guard isNumber || englishDayInitials.contains(first), let match = text.wholeMatch(of: englishClock), match.3 != nil || match.2.contains(":") else { return nil }
        return Measure(kind: .time, before: (match.1 ?? "").trimmingCharacters(in: .whitespaces), number: String(match.2), after: String(match.3 ?? ""))
    }

    /// The measure that a text begins with, and what follows it. Not of "14.30'dan sonra" or "5 dakika sonra", where it is only
    /// a part of what is meant.
    static func leading(_ text: String) -> (measure: Measure, rest: String)? {
        guard hasDigit(text) else { return nil }
        let words = text.split(separator: " ")
        for count in stride(from: min(words.count, 6), through: 1, by: -1) {
            guard let measure = whole(words[..<count].joined(separator: " ")) else { continue }
            if words.count > count, (Language.now == .turkish ? bound : englishBound).contains(words[count].trimmingCharacters(in: .punctuationCharacters)) { return nil }
            return (measure, words[count...].joined(separator: " "))
        }
        return nil
    }

    /// The measure that a text ends with, and what stands before it.
    static func ending(_ text: String) -> (before: String, measure: Measure)? {
        guard hasDigit(text) else { return nil }
        let words = text.split(separator: " ")
        for start in words.indices.dropFirst() {
            if let measure = whole(words[start...].joined(separator: " ")) { return (words[..<start].joined(separator: " "), measure) }
        }
        return nil
    }

    /// Words that make another thing of the measure before them.
    static let bound: Set<String> = [
        "sonra", "önce", "kadar", "itibaren", "beri", "boyunca", "içinde", "arası", "arasında", "civarı", "civarında", "doğru", "fazla", "az", "ve", "ile", "veya", "ya",
        "daha", "üzeri", "üzerinde", "altında",
    ]

    /// "until 8 PM": English says before a measure what Turkish hangs on its end, and then it is no thing with a measure.
    static func isBound(_ text: String) -> Bool { Language.now == .english && ["until", "till", "from", "since", "by", "after", "before", "open"].contains(text.prefix { !$0.isWhitespace }.lowercased()) }

    static let englishBound: Set<String> = ["after", "before", "until", "since", "later", "ago", "more", "less", "and", "or", "to", "of", "left", "from", "or so"]

    // Regex cannot be handed from thread to thread, but nothing ever changes in these
    /// "-1", "- 300", "5 - 10" and "12.000–15.000" are numbers, too.
    private nonisolated(unsafe) static let number = /(?:[-−–+]\s?)?(?:\d{1,3}(?:\.\d{3})+(?:,\d+)?|\d+(?:[.,\/]\d+)?)(?:\s?[-–]\s?(?:\d{1,3}(?:\.\d{3})+(?:,\d+)?|\d+(?:[.,]\d+)?))?/
    nonisolated(unsafe) static let units: [(Kind, Regex<(Substring, Substring, Substring)>)] = [
        (.temperature, Regex { Capture { number }; Capture { /\s?°C?|\s?derece/ } }),
        (.amount, Regex { Capture { number }; Capture { /\s?(?:TL|₺|€|\$|£)|\s(?:lira|avro|euro|dolar|sterlin|kuruş)/ } }),
        (.distance, Regex { Capture { number }; Capture { /\s?(?:km|m|metre|kilometre|mil)(?:\s(?:uzakta|uzaklıkta|ileride|ötede))?/ } }),
        (.amount, Regex { Capture { number }; Capture { /\s?(?:kg|gr|g|ml|lt|cl|GB|MB|TB|kWh|kcal|cm)|\s(?:kilo|gram|litre|kalori|adım|kişi|sayfa|puan)/ } }),
        (.amount, Regex { Capture { number }; Capture { /\s(?:(?:su|çay|kahve) (?:bardağı|fincanı)|bardak|fincan|(?:yemek|tatlı|çay) kaşığı|kaşık|diş|demet|tutam|paket|adet|tane|dilim|avuç|baş)/ } }),
        (.amount, Regex { Capture { number }; Capture { /\s?(?:dk|sn|sa)|\s(?:saat \d+ dakika|saat|dakika|saniye|gün|hafta|ay|yıl)/ } }),
    ]
    /// Signs that stand before the number.
    nonisolated(unsafe) static let portion = /([%₺€$£]\s?\d+(?:[.,]\d+)*)/
    nonisolated(unsafe) static let percent = /([Yy]üzde) (\d+(?:,\d+)?)/
    nonisolated(unsafe) static let clock = Regex {
        Optionally { Capture { OneOrMore { dayWord; /\s/ } } }
        Capture { /(?:[01]?\d|2[0-3])[.:][0-5]\d(?:\s?[-–]\s?(?:[01]?\d|2[0-3])[.:][0-5]\d)?/ }
        Optionally { Capture { /['’](?:da|de|ta|te)/ } }
    }
    nonisolated(unsafe) static let day = /(\d{1,2})(\s(?:Ocak|Şubat|Mart|Nisan|Mayıs|Haziran|Temmuz|Ağustos|Eylül|Ekim|Kasım|Aralık)(?:\s\d{4})?(?:,?\s(?:[Pp]azartesi|[Ss]alı|[Çç]arşamba|[Pp]erşembe|[Cc]umartesi|[Cc]uma|[Pp]azar)(?:\sgünü)?)?(?:['’](?:da|de|ta|te))?)/
    private nonisolated(unsafe) static let dayWord =
        /(?:[Ss]aat|[Hh]er gün|[Hh]er sabah|[Hh]er akşam|[Hh]afta içi(?: her gün)?|[Hh]afta sonu|[Hh]afta sonları|[Bb]ugün|[Yy]arın|[Dd]ün|[Ss]abah|[Aa]kşam|[Öö]ğlen|[Gg]ece|(?:[Pp]azartesi|[Ss]alı|[Çç]arşamba|[Pp]erşembe|[Cc]umartesi|[Cc]uma|[Pp]azar)(?:\sgünü)?|\d{1,2}\s(?:Ocak|Şubat|Mart|Nisan|Mayıs|Haziran|Temmuz|Ağustos|Eylül|Ekim|Kasım|Aralık)(?:['’](?:da|de|ta|te))?)/

    private nonisolated(unsafe) static let englishNumber = /(?:[-−–+]\s?)?(?:\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:[.\/]\d+)?)(?:\s?[-–]\s?(?:\d{1,3}(?:,\d{3})+|\d+(?:\.\d+)?))?/
    nonisolated(unsafe) static let englishUnits: [(Kind, Regex<(Substring, Substring, Substring)>)] = [
        (.temperature, Regex { Capture { englishNumber }; Capture { /\s?°[CF]?|\s?degrees/ } }),
        (.amount, Regex { Capture { englishNumber }; Capture { /%|\s?€|\s(?:percent|dollars?|euros?|pounds?|cents?)/ } }),
        (.distance, Regex { Capture { englishNumber }; Capture { /\s?(?:km|m|mi|ft|yd|miles?|meters?|kilometers?|feet|yards?)(?:\saway)?/ } }),
        (.amount, Regex { Capture { englishNumber }; Capture { /\s?(?:kg|g|lbs?|oz|ml|l|GB|MB|TB|kWh|kcal|cm)|\s(?:cups?|tablespoons?|teaspoons?|cloves?|slices?|pieces?|steps|people|pages|points)/ } }),
        (.amount, Regex { Capture { englishNumber }; Capture { /\s?(?:min|sec|hr?s?)|\s(?:hours? \d+ minutes?|hours?|minutes?|seconds?|days?|weeks?|months?|years?)/ } }),
    ]
    nonisolated(unsafe) static let englishClock = Regex {
        Optionally { Capture { OneOrMore { englishDayWord; /,?\s/ } } }
        Capture { /(?:[01]?\d|2[0-3])(?::[0-5]\d)?(?:\s?[-–]\s?(?:[01]?\d|2[0-3])(?::[0-5]\d)?)?/ }
        Optionally { Capture { /\s?[AaPp]\.?[Mm]\.?/ } }
    }
    private nonisolated(unsafe) static let englishDayWord =
        /(?:[Aa]t|[Oo]n|[Tt]oday|[Tt]omorrow(?: morning| evening)?|[Tt]onight|[Yy]esterday|[Ee]very day|(?:Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day|(?:January|February|March|April|May|June|July|August|September|October|November|December)\s\d{1,2})/
}
