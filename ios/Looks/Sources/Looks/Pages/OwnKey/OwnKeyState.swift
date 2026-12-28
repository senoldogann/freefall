/// The steps the owner can choose his limits from, in cents. Placeholder amounts until the owner has felt real ones; they are
/// changed here only.
public enum OwnKeyLimits {
    /// For one request.
    public static let request = [10, 25, 50, 100]
    /// For one day.
    public static let day = [100, 250, 500, 1_000]
}

/// All that the page "Kendi anahtarın" shows, as a plain value. The key itself is never in here: while it is typed it lives in
/// the binding of the screen, and once kept it is not shown again, not even its end.
public struct OwnKeyState: Equatable, Sendable {
    /// Why the key does not think right now. A refused key that was never kept has no key and this trouble.
    public enum Trouble: Equatable, Sendable {
        /// Anthropic refused the key.
        case refused
        /// No money left on the account at Anthropic.
        case noCredit
        /// Today's own limit is used up.
        case dayLimit
        /// No network.
        case offline
    }

    let hasKey: Bool
    /// Something with the key is in flight: a typed key being checked, or a kept one being removed or checked again. While it is, the page lets nothing else be pressed.
    let isBusy: Bool
    let trouble: Trouble?
    /// What today has cost so far, in cents.
    let usedToday: Int
    /// The chosen steps, in cents: one of `OwnKeyLimits.request` and one of `OwnKeyLimits.day`.
    let requestLimit: Int
    let dayLimit: Int

    public init(hasKey: Bool, isBusy: Bool, trouble: Trouble?, usedToday: Int, requestLimit: Int, dayLimit: Int) {
        self.hasKey = hasKey
        self.isBusy = isBusy
        self.trouble = trouble
        self.usedToday = usedToday
        self.requestLimit = requestLimit
        self.dayLimit = dayLimit
    }

    /// Whether the key thinks right now.
    var isWorking: Bool { hasKey && trouble == nil && !isBusy }

    /// What the key is for, in one sentence.
    var promise: String { "Anahtarın olursa Mac olmadan da kendi kendine düşünürüm." }

    /// What it costs.
    var cost: String { "Kullandıkça Anthropic hesabından ödersin." }

    /// Where the key lies, and that it is never shown again.
    var keyPlace: String { "Anahtar yalnızca bu telefonda durur. Yazdığını bir daha göstermem." }

    /// How the key stands, in a few words.
    var standing: String {
        if isBusy, hasKey { return "Anahtar kontrol ediliyor" }
        return switch trouble {
        case nil: hasKey ? "Anahtarın çalışıyor" : "Anahtar yok"
        case .refused: "Anahtar kabul edilmedi"
        case .noCredit: "Hesapta para kalmadı"
        case .dayLimit: "Bugünkü sınır doldu"
        case .offline: "İnternet yok"
        }
    }

    /// What today has cost, of how much it may.
    var usedWords: String { "Bugün \(Self.money(usedToday)) kullandın, sınır \(Self.money(dayLimit))" }

    /// What is wrong and what the owner can do about it.
    var troubleWords: String? {
        return switch trouble {
        case nil: nil
        case .refused: hasKey ? "Anthropic bu anahtarı kabul etmedi. Anahtarı silip yenisini yaz." : "Anthropic bu anahtarı kabul etmedi. Doğrusunu yazıp yeniden dene."
        case .noCredit: "Anthropic hesabında para kalmadı, para yüklemen gerek."
        case .dayLimit: "Düşünme isteyen işler yarına kalır; düşünmeden olanları yine yaparım. Sınırı aşağıdan büyütebilirsin."
        case .offline: "İnternet gelince kendiliğinden çalışırım."
        }
    }

    /// What reaching a limit means, beside the steps.
    var limitsNote: String { "Sınıra ulaşan istek orada biter; o ana kadar yapılanlar yapılmış kalır." }

    /// Where a key is made, while there is none.
    var consoleLine: String { "Anahtar Claude Console'da yapılır; orada da harcama sınırı koyabilirsin." }

    /// What goes where.
    var facts: [Fact] {
        [Fact(.globe, "Söylediklerin ve okuduğum sayfalardaki yazılar telefondan doğrudan Anthropic'e gider. Parola, kart ve kodları göndermem.")]
    }

    struct Fact: Equatable, Identifiable {
        let glyph: Glyph
        let text: String
        var id: String { text }

        init(_ glyph: Glyph, _ text: String) {
            self.glyph = glyph
            self.text = text
        }
    }

    /// Cents as dollars, with a comma: 250 is "2,50 $".
    static func money(_ cents: Int) -> String {
        let whole = abs(cents) / 100
        let rest = abs(cents) % 100
        var digits = String(whole)
        var grouped = ""
        while digits.count > 3 {
            grouped = "." + String(digits.suffix(3)) + grouped
            digits = String(digits.dropLast(3))
        }
        return "\(cents < 0 ? "-" : "")\(digits + grouped),\(rest < 10 ? "0" : "")\(rest) $"
    }
}

/// What the owner can do on the page "Kendi anahtarın". The app asks first where something is lost.
@MainActor
public struct OwnKeyActions {
    /// Checks the key that was typed, and keeps it.
    let keepKey: () -> Void
    let dropKey: () -> Void
    /// Opens the Claude Console, where a key is made. What exactly opens is the app's to decide.
    let openConsole: () -> Void
    /// The chosen step, in cents.
    let setRequestLimit: (Int) -> Void
    let setDayLimit: (Int) -> Void

    public init(keepKey: @escaping () -> Void, dropKey: @escaping () -> Void, openConsole: @escaping () -> Void, setRequestLimit: @escaping (Int) -> Void, setDayLimit: @escaping (Int) -> Void) {
        self.keepKey = keepKey
        self.dropKey = dropKey
        self.openConsole = openConsole
        self.setRequestLimit = setRequestLimit
        self.setDayLimit = setDayLimit
    }

    /// For a picture, which nobody can press.
    public static let none = OwnKeyActions(keepKey: {}, dropKey: {}, openConsole: {}, setRequestLimit: { _ in }, setDayLimit: { _ in })
}
