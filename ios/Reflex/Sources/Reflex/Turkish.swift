import Foundation

/// Says days and times the way a person would, on the screen in digits and out loud in words.
public struct Turkish: Sendable {
    private let calendar: Calendar

    public init(calendar: Calendar) { self.calendar = calendar }

    /// "bugün", "yarın", "cuma günü", "29 Aralık salı"
    public func day(_ date: Date, now: Date) -> String {
        let distance = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        switch distance {
        case 0: return "bugün"
        case 1: return "yarın"
        case 2...6: return "\(weekday(date)) günü"
        default: return "\(calendar.component(.day, from: date)) \(Self.months[calendar.component(.month, from: date) - 1]) \(weekday(date))"
        }
    }

    public func weekday(_ date: Date) -> String { Self.weekdays[calendar.component(.weekday, from: date) - 1] }

    /// "24 Aralık 2026, perşembe"
    public func date(_ date: Date) -> String {
        "\(calendar.component(.day, from: date)) \(Self.months[calendar.component(.month, from: date) - 1]) \(calendar.component(.year, from: date)), \(weekday(date))"
    }

    /// "07.00"
    public func time(_ date: Date) -> String {
        String(format: "%02d.%02d", calendar.component(.hour, from: date), calendar.component(.minute, from: date))
    }

    /// "07.00'de"
    public func at(_ date: Date) -> String {
        let minute = calendar.component(.minute, from: date)
        return time(date) + "'" + Self.locative(minute == 0 ? calendar.component(.hour, from: date) : minute)
    }

    /// "her gün", "hafta içi her gün", "hafta sonları", "salı ve cuma günleri"
    public func days(_ days: Set<Int>) -> String {
        switch days {
        case Set(1...7): return "her gün"
        case [2, 3, 4, 5, 6]: return "hafta içi her gün"
        case [1, 7]: return "hafta sonları"
        default:
            // the week begins on Monday
            let names = days.sorted { ($0 + 5) % 7 < ($1 + 5) % 7 }.map { Self.weekdays[$0 - 1] }
            return (names.count > 1 ? names.dropLast().joined(separator: ", ") + " ve " + names[names.count - 1] : names.joined()) + " günleri"
        }
    }

    /// "10 dakika", "1 saat 20 dakika"
    public static func duration(_ seconds: Int) -> String {
        let parts = [(seconds / 3600, "saat"), (seconds % 3600 / 60, "dakika"), (seconds % 60, "saniye")]
        return parts.filter { $0.0 > 0 }.map { "\($0.0) \($0.1)" }.joined(separator: " ")
    }

    private static let weekdays = ["pazar", "pazartesi", "salı", "çarşamba", "perşembe", "cuma", "cumartesi"]
    private static let months = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]

    // MARK: numbers

    private static let ones = ["", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"]
    private static let tens = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"]

    /// The ending for "at", which follows the sound of the number's last word.
    static func locative(_ number: Int) -> String {
        if number == 0 { return "da" }
        if number % 10 == 0 { return ["", "da", "de", "da", "ta", "de"][min(number / 10, 5)] }
        return ["", "de", "de", "te", "te", "te", "da", "de", "de", "da"][number % 10]
    }

    /// 1984 is "bin dokuz yüz seksen dört".
    public static func words(_ number: Int) -> String {
        if number < 0 { return "eksi " + words(-number) }
        if number == 0 { return "sıfır" }
        var left = number
        var parts: [String] = []
        for (size, name) in [(1_000_000_000, "milyar"), (1_000_000, "milyon"), (1_000, "bin")] where left >= size {
            let count = left / size
            parts += count == 1 && size == 1_000 ? [name] : [words(count), name]
            left %= size
        }
        if left >= 100 {
            parts += left / 100 == 1 ? ["yüz"] : [ones[left / 100], "yüz"]
            left %= 100
        }
        parts += [tens[left / 10], ones[left % 10]]
        return parts.filter { !$0.isEmpty }.joined(separator: " ")
    }

    /// A text as it is to be read out: numbers, times, percentages and degrees in words. Voices that learned from books
    /// stumble over digits.
    public static func spoken(_ text: String) -> String {
        // a date: 29.12.2026
        var text = text.replacing(/\b(0?[1-9]|[12]\d|3[01])\.(0?[1-9]|1[0-2])\.((?:19|20)\d\d)\b/) { "\(Int($0.1) ?? 0) \(months[(Int($0.2) ?? 1) - 1]) \($0.3)" }
        // the points of 1.250.000 are only there for the eye
        text = text.replacing(/\b\d{1,3}(?:\.\d{3})+\b/) { $0.0.replacing(".", with: "") }
        text = text.replacing(/([₺€$£])\s?(\d+(?:,\d+)?)/) { "\($0.2) \($0.1)" }
        text = text.replacing(/(\d)\s?(₺|TL\b|€|\$|£|km\/s\b|km\b|m²|m\b|cm\b|kg\b|g\b|dk\b|sn\b|GB\b|MB\b)/) { "\($0.1) \(units[String($0.2)] ?? String($0.2))" }
        text = text.replacing(/%\s?(\d+)/) { "yüzde \($0.1)" }
        text = text.replacing(/(\d+)\s?%/) { "yüzde \($0.1)" }
        text = text.replacing(/[-−–](\d)/) { match in
            // "-2" is a temperature, "9-10" is not
            match.range.lowerBound == text.startIndex || text[text.index(before: match.range.lowerBound)].isWhitespace ? "eksi \(match.1)" : "-\(match.1)"
        }
        text = text.replacing(/(\d+)\s?°C?/) { "\($0.1) derece" }
        // a time: 07.00, 15:30, with the ending of its case
        text = text.replacing(/\b([01]?\d|2[0-3])[.:]([0-5]\d)(['’]\p{L}+)?(?![.:]?\d)/) { match in
            guard let hour = Int(match.1), let minute = Int(match.2) else { return String(match.0) }
            let clock = minute == 0 ? words(hour) : minute == 30 && hour > 0 ? "\(words(hour)) buçuk" : "\(words(hour)) \(words(minute))"
            let ending = match.3.map { String($0.dropFirst()) } ?? ""
            // "otuzda" becomes "buçukta"
            return clock + (minute == 30 && hour > 0 && !ending.isEmpty ? ["da": "ta", "a": "a", "dan": "tan", "u": "u"][ending] ?? ending : ending)
        }
        text = text.replacing(/(\d+),(\d+)/) { "\(Int($0.1).map(words) ?? String($0.1)) virgül \(Int($0.2).map(words) ?? String($0.2))" }
        // a version: 27.2
        text = text.replacing(/(\d+)\.(\d+)(?!\d)/) { "\(Int($0.1).map(words) ?? String($0.1)) nokta \(Int($0.2).map(words) ?? String($0.2))" }
        text = text.replacing(/(\d+)(['’])(\p{L}+)/) { "\(Int($0.1).map(words) ?? String($0.1))\($0.3)" }
        // telephone numbers in the groups people say them in
        text = text.replacing(/\b(0\d{3})(\d{3})(\d{2})(\d{2})\b/) { "\($0.1), \($0.2), \($0.3), \($0.4)" }
        text = text.replacing(/\b0([1-9]\d{2})\b/) { "sıfır \($0.1)" }
        // digits one by one where a number would mean nothing
        text = text.replacing(/\d+/) { match in
            guard match.0.count <= 9, !match.0.hasPrefix("0") || match.0.count == 1, let number = Int(match.0) else {
                return match.0.compactMap { $0.wholeNumberValue.map(words) }.joined(separator: " ")
            }
            return words(number)
        }
        return text
    }

    private static let units = [
        "₺": "lira", "TL": "lira", "€": "avro", "$": "dolar", "£": "sterlin", "km/s": "kilometre saatte", "km": "kilometre", "m²": "metrekare", "m": "metre",
        "cm": "santimetre", "kg": "kilo", "g": "gram", "dk": "dakika", "sn": "saniye", "GB": "gigabayt", "MB": "megabayt",
    ]

    /// Foreign names spelled the way a Turk says them, for a voice that has only ever read Turkish.
    public static func sounded(_ text: String) -> String {
        names.reduce(text) { text, name in text.replacing(name.0) { "\($0.1)\(name.1)" } }
    }

    /// Found by letting the voices say each spelling and choosing one that dictation wrote down as the name.
    private nonisolated(unsafe) static let names: [(Regex<(Substring, Substring)>, String)] = [
        ("WhatsApp", "vatsap"), ("App Store", "ep stor"), ("Apple", "epıl"), ("iPhone", "ayfon"), ("iPad", "aypet"), ("iCloud", "ayklaud"),
        ("iOS", "ayoes"), ("MacBook", "mekbuk"), ("Mac", "mek"), ("AirPods", "eyrpods"), ("FaceTime", "feystaym"), ("Face ID", "feys aydi"),
        ("YouTube", "yutub"), ("Spotify", "spotifay"), ("Netflix", "netfliks"), ("Google", "gugıl"), ("Gmail", "cimeyl"), ("Chrome", "krom"),
        ("Facebook", "feysbuk"), ("Twitter", "tvitır"), ("LinkedIn", "linkdin"), ("Discord", "diskord"), ("Microsoft", "maykrosoft"),
        ("Zoom", "zuum"), ("Bluetooth", "blutuut"), ("Wi-?Fi", "vayfay"), ("ChatGPT", "çet ci pi ti"), ("Claude", "klod"), ("Freefall", "frifol"),
        ("PDF", "pe de fe"), ("SMS", "es em es"), ("GPS", "ci pi es"),
    ].compactMap { name, sound in (try? Regex("(^|[^\\p{L}])\(name)(?!\\p{L})", as: (Substring, Substring).self).ignoresCase()).map { ($0, sound) } }
}
