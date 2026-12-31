import Foundation

/// Says days and times the way a person would, on the screen in digits and out loud in words.
public struct Turkish: Sendable {
    private let calendar: Calendar

    public init(calendar: Calendar) {
        // The words below are Gregorian, but the day and time follow the supplied time zone.
        if calendar.identifier == .gregorian {
            self.calendar = calendar
        } else {
            var gregorian = Calendar(identifier: .gregorian)
            gregorian.timeZone = calendar.timeZone
            self.calendar = gregorian
        }
    }

    /// "bugün", "yarın", "cuma günü", "29 Aralık salı". In the hours in which he calls the day that has begun tomorrow, the next one has its name.
    public func day(_ date: Date, now: Date) -> String {
        let distance = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        switch distance {
        case 0: return "bugün"
        case 1 where calendar.daysToTomorrow(now) == 1: return "yarın"
        case 1...6: return "\(weekday(date)) günü"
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

    /// The times in a sentence of the Mac, which writes "08:00", the way they are written here.
    public static func dotted(_ text: String) -> String { text.replacing(/\b(\d{2}):(\d{2})\b/) { "\($0.1).\($0.2)" } }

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

    /// A text as it is to be read out: numbers, times, money and signs in words. Voices that learned from books stumble over
    /// digits.
    public static func spoken(_ text: String) -> String {
        var text = text
        for (short, long) in abbreviations { text = text.replacing(short, with: long) }
        // addresses: ali@example.com, www.hsl.fi
        text = text.replacing(/(?:https?:\/\/|www\.)/, with: "")
        text = text.replacing(/[\w.\-]+@[\w\-]+(?:\.[\w\-]+)+|\b[a-z][\w\-]*(?:\.[a-z][\w\-]*)*\.(?:com|net|org|gov|edu|tr|fi|de|io|app)\b/) {
            $0.0.replacing("@", with: " et ").replacing(".", with: " nokta ")
        }
        // a code means nothing as a number
        text = text.replacing(/((?:[Kk]od|[Şş]ifre|PIN|[Pp]in)\p{L}*:?\s)(\d{4,8})(?!\d)/) { "\($0.1)\(digits(String($0.2)))" }
        // a telephone number in the groups people say it in
        text = text.replacing(/\b0(\d{3})\s?(\d{3})\s?(\d{2})\s?(\d{2})\b/.wordBoundaryKind(.simple)) { "sıfır \($0.1), \($0.2), \($0.3), \($0.4)" }
        // any country's, with a plus or a leading nought, read group by group as written
        text = text.replacing(/(^|[^\d+])(\+\d{1,3}(?:[ \-]\d{2,7})+|0\d{2,3}(?:[ \-]\d{2,7})+|\+\d{7,15})(?!\d)/) { match in
            let groups = match.2.split(whereSeparator: { $0 == " " || $0 == "-" }).map(String.init)
            let digits = groups.joined().filter(\.isNumber).count
            guard (7...15).contains(digits) else { return String(match.0) }
            return match.1 + groups.map { group in
                var group = group, said: [String] = []
                if group.hasPrefix("+") { said.append("artı"); group.removeFirst() }
                while group.hasPrefix("0") { said.append("sıfır"); group.removeFirst() }
                // nobody hears billions in a number that was written without a gap
                if !group.isEmpty { said.append(group.count > 4 ? Self.digits(group) : words(Int(group) ?? 0)) }
                return said.joined(separator: " ")
            }.joined(separator: ", ")
        }
        // a date: 29.12.2026
        text = text.replacing(/\b(0?[1-9]|[12]\d|3[01])\.(0?[1-9]|1[0-2])\.((?:19|20)\d\d)\b/.wordBoundaryKind(.simple)) { "\(Int($0.1) ?? 0) \(months[(Int($0.2) ?? 1) - 1]) \($0.3)" }
        text = text.replacing(/([₺€$£])\s?(\d+(?:\.\d{3})*(?:,\d+)?)/) { "\($0.2) \($0.1)" }
        // the points of 1.250.000 are only there for the eye. A longer number without them is no amount and is read digit by digit
        text = text.replacing(/(^|[^\d.,])(\d{1,3}(?:\.\d{3})+)(?!\d)(,\d+)?/) { match in
            let plain = match.2.replacing(".", with: ""), fraction = match.3 ?? ""
            guard plain.count > 9, let rest = Int(plain.suffix(9)) else { return "\(match.1)\(plain)\(fraction)" }
            return "\(match.1)\(plain.dropLast(9)) milyar" + (rest == 0 && fraction.isEmpty ? "" : " \(rest)\(fraction)")
        }
        text = text.replacing(/milyar\s?(₺|TL|€|\$|£)(['’](\p{L}+))?(?![\p{L}\d])/) {
            "milyar \(units[String($0.1)] ?? String($0.1))\(ending($0.2, $0.3, unit: String($0.1), word: units[String($0.1)] ?? ""))"
        }
        text = text.replacing(/(\d+),(\d\d)\s?(₺|TL|€|\$|£)(['’](\p{L}+))?/) { match in
            let (whole, part) = coins[String(match.3)] ?? ("", "")
            // a nought half is not said, and the ending follows the word that remains
            if Int(match.2) == 0 { return "\(match.1) \(whole)\(ending(match.4, match.5, unit: String(match.3), word: whole))" }
            if Int(match.1) == 0 { return "\(Int(match.2) ?? 0) \(part)\(ending(match.4, match.5, unit: String(match.3), word: part))" }
            return "\(match.1) \(whole) \(Int(match.2) ?? 0) \(part)\(ending(match.4, match.5, unit: String(match.3), word: part))"
        }
        text = text.replacing(/(\d)\s?(₺|TL|€|\$|£|km\/sa|km\/s|m\/s|m2|km|m²|cm|mm|m|kg|gr|g|dk|sn|sa|GB|MB|TB|kWh)(['’](\p{L}+))?(?![\p{L}\d])/) {
            "\($0.1) \(units[String($0.2)] ?? String($0.2))\(ending($0.3, $0.4, unit: String($0.2), word: units[String($0.2)] ?? ""))"
        }
        text = text.replacing(/(\d)G(?![\p{L}\d])/) { "\($0.1) ge" }
        text = text.replacing(/%\s?(\d+)/) { "yüzde \($0.1)" }
        text = text.replacing(/(\d+)\s?%/) { "yüzde \($0.1)" }
        // "9-10 arası" is a span, "3-1" a score, "-2" a temperature
        text = text.replacing(/(\d)\s?[-–]\s?(\d[\d.:]*)(?=\s+aras)/) { "\($0.1) ile \($0.2)" }
        text = text.replacing(/(\d)[-–](\d)/) { "\($0.1) \($0.2)" }
        text = text.replacing(/(^|\s)[-−–](\d)/) { "\($0.1)eksi \($0.2)" }
        text = text.replacing(/(^|[\s(])\+(\d)/) { "\($0.1)artı \($0.2)" }
        text = text.replacing(/(\d+)\s?°C?/) { "\($0.1) derece" }
        // a version only after sürüm, iOS, macOS or a word with an inner capital. After the last an ending makes a time of it: "WhatsApp 07.00'de"
        text = text.replacing(/(^|[^\p{L}])(\p{L}+)(:?)\s(\d+(?:\.\d+)+)(?:['’](\p{L}+))?(?!\d|\.\d|['’]\p{L})/) { match in
            let word = String(match.2)
            let isSurely = word.lowercased().hasPrefix("sürüm") || word == "iOS" || word == "macOS"
            guard isSurely || (match.5 == nil && word.dropFirst().contains(where: \.isUppercase)) else { return String(match.0) }
            return "\(match.1)\(word)\(match.3) \(match.4.split(separator: ".").map(number).joined(separator: " nokta "))\(match.5 ?? "")"
        }
        // a day and month with no year is a date only when the day cannot be an hour: 29.12'de, but 07.05'te is a time
        text = text.replacing(/(^|[^\d.,])(2[4-9]|3[01])\.(0?[1-9]|1[0-2])(['’](\p{L}+))?(?!\.\d|\d)/) { match in
            var month = months[(Int(match.3) ?? 1) - 1]
            let said = ending(match.4, match.5, unit: "", word: month)
            if month.hasSuffix("k"), let first = said.first, "aeıioöuü".contains(first) { month = String(month.dropLast()) + "ğ" }
            return "\(match.1)\(Int(match.2) ?? 0) \(month)\(said)"
        }
        // a time: 07.00, 15:30, with the ending of its case
        text = text.replacing(/(^|[^\d.,])([01]?\d|2[0-3]|24)[.:]([0-5]\d)(['’]\p{L}+)?(?![.:]?\d)/) { match in
            guard let hour = Int(match.2), let minute = Int(match.3), hour < 24 || minute == 0 else { return String(match.0) }
            return match.1 + clock(hour, minute, ending: match.4.map { String($0.dropFirst()) } ?? "")
        }
        text = text.replacing(/(\d+),(\d+)/) { "\(number($0.1)) virgül \($0.2.hasPrefix("0") ? digits(String($0.2)) : number($0.2))" }
        // a version: 27.2, 27.3.1
        text = text.replacing(/(\d+(?:\.\d+)+)(?!\d)/) { $0.1.split(separator: ".").map(number).joined(separator: " nokta ") }
        // "2.000.000.000. sırada" has become "2 milyar. sırada" above
        text = text.replacing(/milyar\.(?=\s\p{Ll})/, with: "milyarıncı")
        // "3. sırada", but not "Saat 3. Sonra"
        text = text.replacing(/\b(\d+)\.(?=\s\p{Ll})/.wordBoundaryKind(.simple)) { ordinal(Int($0.1) ?? 0) }
        text = text.replacing(/(\d+)['’](\p{L}+)/) { "\(number($0.1))\($0.2)" }
        return text.replacing(/\d+/) { number($0.0) }
    }

    /// The same for the iPhone's own voice, which reads numbers by itself and only stumbles over these.
    public static func readable(_ text: String) -> String {
        text.replacing(/(^|[^\d.,])([01]?\d|2[0-3])\.([0-5]\d)(?=['’\s,!?]|\.?$|\.\s)/) { "\($0.1)\($0.2):\($0.3)" }
            .replacing(/((?:[Kk]od|[Şş]ifre|PIN|[Pp]in)\p{L}*:?\s)(\d{4,8})(?!\d)/) { "\($0.1)\(digits(String($0.2)))" }
    }

    /// The ending written after a unit fits how the unit is spelled, not the word said: "500 TL'ye" is liraya, after the
    /// coins kuruşa, "3 km'de" kilometrede. The apostrophe falls away and the ending follows the word said.
    private static func ending(_ written: Substring?, _ letters: Substring?, unit: String, word: String) -> String {
        guard let written, let letters, let lastVowel = word.last(where: { "aeıioöuü".contains($0) }) else { return written.map(String.init) ?? "" }
        var ending = String(letters)
        // 25.04'te was written for "dört", and Nisan wants "da", as every word does that does not end in one of these
        if let last = word.last, !"fstkçşhp".contains(last), ending.hasPrefix("t") { ending = "d" + ending.dropFirst() }
        if let last = word.last, !"aeıioöuü".contains(last) {
            // the word said ends in a consonant, so the buffer letter of TL'ye, TL'yi, TL'nin and TL'si falls away
            if ending.hasPrefix("y") || ["nın", "nin", "nun", "nün"].contains(ending) { ending.removeFirst() }
            else if ending.hasPrefix("s"), ending.count == 2 || "ynd".contains(ending.dropFirst(2).first ?? " ") { ending.removeFirst() }
            if "fstkçşhp".contains(last) {
                if ending.hasPrefix("d") { ending = "t" + ending.dropFirst() }
                if ending.hasPrefix("c") { ending = "ç" + ending.dropFirst() }
            }
        }
        // and one that ends in a vowel needs the buffer letter: 12 kg'ı is kiloyu, 5 km'in kilometrenin
        else if let first = ending.first, "aeıioöuü".contains(first) { ending = (ending.hasSuffix("n") ? "n" : "y") + ending }
        // the vowels follow the word said; a final ki stays ki
        // saat is said with a front ending: saatte, saati
        let low: Character = word.hasSuffix("saat") ? "e" : "aıou".contains(lastVowel) ? "a" : "e"
        let high: Character = word.hasSuffix("saat") ? "i" : "aı".contains(lastVowel) ? "ı" : "ei".contains(lastVowel) ? "i" : "ou".contains(lastVowel) ? "u" : "ü"
        let tail = ending.hasSuffix("ki") && ending.count > 2 ? "ki" : ""
        let body = tail.isEmpty ? ending : String(ending.dropLast(2))
        return String(body.map { "ae".contains($0) ? low : "ıiuü".contains($0) ? high : $0 }) + tail
    }

    private static let abbreviations = [
        "Dr. ": "doktor ", "Prof. ": "profesör ", "Doç. ": "doçent ", "Av. ": "avukat ", "Sn. ": "sayın ", "vb.": "ve benzeri", "vs.": "vesaire",
        "örn.": "örneğin", "bkz.": "bakınız", "Cad.": "Caddesi", "Sok.": "Sokağı", "Mah.": "Mahallesi", "No:": "numara ", "Tel:": "telefon ",
    ]
    private static let coins = ["₺": ("lira", "kuruş"), "TL": ("lira", "kuruş"), "€": ("avro", "sent"), "$": ("dolar", "sent"), "£": ("sterlin", "peni")]
    private static let units = [
        "₺": "lira", "TL": "lira", "€": "avro", "$": "dolar", "£": "sterlin", "km/sa": "kilometre saatte", "km/s": "kilometre saatte",
        "m/s": "metre saniyede", "km": "kilometre", "m2": "metrekare", "m²": "metrekare", "m": "metre",
        "cm": "santimetre", "mm": "milimetre", "kg": "kilo", "gr": "gram", "g": "gram", "sa": "saat", "dk": "dakika", "sn": "saniye", "GB": "gigabayt",
        "MB": "megabayt", "TB": "terabayt", "kWh": "kilovat saat",
    ]

    /// "yedi buçukta", "on dört otuzda", "on üç sıfır beş", "gece on iki buçukta", "gece yarısında"
    private static func clock(_ hour: Int, _ minute: Int, ending: String) -> String {
        if minute == 0 {
            guard hour == 0 || hour == 24 else { return words(hour) + ending }
            // what was written fits "sıfır" or "dört": 24.00'te is yarısında, 24.00'e yarısına, 00.00'ın yarısının
            let tail = ending.hasSuffix("ki") && ending.count > 2 ? "ki" : ""
            var said = String(ending.dropLast(tail.count).map { ["e": "a", "i": "ı", "ö": "o", "ü": "u"][$0] ?? $0 })
            if said.hasPrefix("y") { said.removeFirst() }
            if said.hasPrefix("t") { said = "d" + said.dropFirst() }
            return "gece yarısı" + (said.isEmpty || said.hasPrefix("n") ? said : "n" + said) + tail
        }
        let said = hour == 0 ? "gece on iki" : words(hour)
        if minute == 30, hour <= 12 {
            // "otuzda" becomes "buçukta", "otuza" becomes "buçuğa", "otuzunda" buçuğunda
            guard let first = ending.first else { return said + " buçuk" }
            if "aeıioöuü".contains(first) { return said + " buçuğ" + ending }
            if first == "s" || (first == "y" && ending.dropFirst().first.map { "aeıioöuü".contains($0) } == true) {
                return said + " buçuğ" + ending.dropFirst()
            }
            if first == "y" { return said + " buçuk" + ending.dropFirst() }
            if first == "d" { return said + " buçukt" + ending.dropFirst() }
            if first == "c" { return said + " buçukç" + ending.dropFirst() }
            return said + " buçuk" + ending
        }
        return said + (minute < 10 ? " sıfır " : " ") + words(minute) + ending
    }

    /// A number in words, or its digits one by one where it is too long or begins with a nought.
    private static func number(_ text: Substring) -> String {
        guard text.count <= 9, !text.hasPrefix("0") || text.count == 1, let number = Int(text) else { return digits(String(text)) }
        return words(number)
    }

    private static func digits(_ text: String) -> String {
        let words = text.compactMap { $0.wholeNumberValue.map(Self.words) }
        // six of them are easier to follow in two halves
        guard words.count == 6 else { return words.joined(separator: " ") }
        return words[..<3].joined(separator: " ") + ", " + words[3...].joined(separator: " ")
    }

    /// 23 is "yirmi üçüncü".
    static func ordinal(_ number: Int) -> String {
        var parts = words(number).split(separator: " ").map(String.init)
        let last = parts.removeLast()
        let endings = ["bir": "birinci", "iki": "ikinci", "üç": "üçüncü", "dört": "dördüncü", "beş": "beşinci", "altı": "altıncı", "yedi": "yedinci", "sekiz": "sekizinci",
                       "dokuz": "dokuzuncu", "milyon": "milyonuncu", "milyar": "milyarıncı", "on": "onuncu", "yirmi": "yirminci", "otuz": "otuzuncu", "kırk": "kırkıncı", "elli": "ellinci", "altmış": "altmışıncı",
                       "yetmiş": "yetmişinci", "seksen": "sekseninci", "doksan": "doksanıncı", "yüz": "yüzüncü", "bin": "bininci", "sıfır": "sıfırıncı"]
        return (parts + [endings[last] ?? last + "ıncı"]).joined(separator: " ")
    }

    /// Foreign names spelled the way a Turk says them, for a voice that has only ever read Turkish.
    public static func sounded(_ text: String) -> String {
        let text = names.reduce(text) { text, name in text.replacing(name.0) { "\($0.1)\(name.1)" } }
        // TBMM and THY cannot be read as words
        return text.replacing(/(^|[^\p{L}])([BCÇDFGHJKLMNPRSŞTVYZ]{2,6})(?!\p{L})/) { "\($0.1)\($0.2.map { letters[$0] ?? String($0) }.joined(separator: " "))" }
    }

    private static let letters: [Character: String] = [
        "B": "be", "C": "ce", "Ç": "çe", "D": "de", "F": "fe", "G": "ge", "H": "he", "J": "je", "K": "ka", "L": "le", "M": "me", "N": "ne", "P": "pe",
        "R": "re", "S": "se", "Ş": "şe", "T": "te", "V": "ve", "Y": "ye", "Z": "ze",
    ]

    /// Found by letting the voices say each spelling and choosing one that dictation wrote down as the name. What suits one of
    /// the two networks suits the other.
    private nonisolated(unsafe) static let names: [(Regex<(Substring, Substring)>, String)] = [
        ("WhatsApp", "vatsap"), ("App Store", "ep stor"), ("Apple", "epıl"), ("iPhone", "ayfon"), ("iPad", "aypet"), ("iCloud", "ayklaud"),
        ("iOS", "ayoes"), ("MacBook", "mekbuk"), ("Mac", "mek"), ("AirPods", "eyrpods"), ("FaceTime", "feystaym"), ("Face ID", "feys aydi"),
        ("YouTube", "yutub"), ("Spotify", "spotifay"), ("Netflix", "netfliks"), ("Google", "gugıl"), ("Gmail", "cimeyl"), ("Chrome", "krom"),
        ("Facebook", "feysbuk"), ("Twitter", "tvitır"), ("LinkedIn", "linkdin"), ("Discord", "diskord"), ("Microsoft", "maykrosoft"),
        ("Zoom", "zuum"), ("Bluetooth", "blutuut"), ("Wi-?Fi", "vayfay"), ("ChatGPT", "çet ci pi ti"), ("Claude", "klod"), ("Freefall", "fri fol"),
        ("euro", "avro"), ("PDF", "pe de fe"), ("SMS", "es em es"), ("GPS", "ci pi es"), ("Touch ID", "taç ay di"), ("CarPlay", "kar pley"),
        ("Outlook", "aut luk"), ("Teams", "tiims"), ("OneDrive", "van drayv"), ("Word", "vörd"), ("Skype", "skayp"), ("Viber", "vaybır"),
        ("Reddit", "redit"), ("Tinder", "tindır"), ("SoundCloud", "saund klaud"), ("Steam", "stiim"), ("Xbox", "eks boks"),
        ("Airbnb", "eyr bi en bi"), ("Samsung", "samsunk"), ("IKEA", "ikeya"), ("Nike", "nayki"), ("McDonald['’]?s", "mekdonılds"),
        ("Coca[- ]Cola", "koka kola"),
    ].compactMap { name, sound in (try? Regex("(^|[^\\p{L}])\(name)(?!\\p{L})", as: (Substring, Substring).self).ignoresCase()).map { ($0, sound) } }
}
