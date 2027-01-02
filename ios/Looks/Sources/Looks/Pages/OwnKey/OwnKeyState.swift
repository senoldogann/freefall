import Foundation

/// The steps the owner can choose his limits from, in cents. Placeholder amounts until the owner has felt real ones; they are
/// changed here only.
public enum OwnKeyLimits {
    /// For one request. With less than the first one the dearer models could not even be asked: that much is held for a question before it goes.
    public static let request = [25, 50, 100, 200]
    /// For one day.
    public static let day = [100, 250, 500, 1_000]
}

/// How much a model thinks before it answers, as the providers write it.
public enum ThinkingEffort: String, Codable, Sendable, CaseIterable {
    case none, minimal, low, medium, high, xhigh, max

    public var name: String {
        switch self {
        case .none: localized("Kapalı")
        case .minimal: localized("En az")
        case .low: localized("Az")
        case .medium: localized("Orta")
        case .high: localized("Çok")
        case .xhigh: localized("Daha çok")
        case .max: localized("En çok")
        }
    }
}

/// One whose models the phone can ask with a key of the owner's.
public struct KeyHouse: Identifiable, Hashable, Sendable {
    public let id: String
    /// What its models are called for short, such as "Claude".
    let name: String
    /// Whose account is charged, such as "Anthropic", and to whom the words go: "Anthropic'e".
    public let company: String
    let toCompany: String
    /// Where a key is made.
    let console: String
    /// Only Claude is trusted to judge what may be done without asking.
    let isClaude: Bool

    public init(id: String, name: String, company: String, toCompany: String, console: String, isClaude: Bool) {
        self.id = id
        self.name = name
        self.company = company
        self.toCompany = toCompany
        self.console = console
        self.isClaude = isClaude
    }
}

/// All that the page "Kendi anahtarın" shows, as a plain value. The key itself is never in here: while it is typed it lives in
/// the binding of the screen, and once kept it is not shown again, not even its end.
public struct OwnKeyState: Equatable, Sendable {
    /// Why the key does not think right now. A refused key that was never kept has no key and this trouble.
    public enum Trouble: Equatable, Sendable {
        /// The key was refused.
        case refused
        /// No money left on the account.
        case noCredit
        /// Today's own limit is used up.
        case dayLimit
        /// No network.
        case offline
        /// Something else, in the words of whoever was asked.
        case other(String)
    }

    /// All that can be chosen, and the one that is.
    let houses: [KeyHouse]
    let house: KeyHouse
    /// The model that thinks. Nil until one is chosen.
    let model: BrainModel?
    /// How much it can be told to think, and how much it is told. Nil: as little as the work needs.
    let efforts: [ThinkingEffort]
    let effort: ThinkingEffort?
    let hasKey: Bool
    /// Something with the key is in flight: a typed key being checked, or a kept one being removed or checked again. While it is, the page lets nothing else be pressed.
    let isBusy: Bool
    let trouble: Trouble?
    /// What today has cost so far, in cents. Nil if nobody can tell.
    let usedToday: Int?
    /// The chosen steps, in cents: one of `OwnKeyLimits.request` and one of `OwnKeyLimits.day`.
    let requestLimit: Int
    let dayLimit: Int

    public init(houses: [KeyHouse], house: KeyHouse, model: BrainModel?, efforts: [ThinkingEffort], effort: ThinkingEffort?, hasKey: Bool, isBusy: Bool, trouble: Trouble?, usedToday: Int?, requestLimit: Int, dayLimit: Int) {
        self.houses = houses
        self.house = house
        self.model = model
        self.efforts = efforts
        self.effort = effort
        self.hasKey = hasKey
        self.isBusy = isBusy
        self.trouble = trouble
        self.usedToday = usedToday
        self.requestLimit = requestLimit
        self.dayLimit = dayLimit
    }

    /// Whether the key thinks right now.
    var isWorking: Bool { hasKey && model != nil && trouble == nil && !isBusy }

    /// What the key is for, in one sentence.
    var promise: String { localized("Anahtarın olursa Mac olmadan da kendi kendine düşünürüm.") }

    /// The first is what Freefall takes by itself.
    var effortsToChoose: [ThinkingEffort?] { [nil] + efforts }

    static func name(of effort: ThinkingEffort?) -> String { effort?.name ?? localized("Otomatik") }

    /// Beside the model, once there is something to choose.
    var effortNote: String? { hasKey && !efforts.isEmpty ? localized("Az düşününce daha hızlı ve ucuz olur, çok düşününce zor işlerde daha az yanılır. Otomatik, az düşünür.") : nil }

    /// What it costs.
    var cost: String { localized("Kullandıkça \(house.company) hesabından ödersin.") }

    /// Where the key lies, and that it is never shown again.
    var keyPlace: String { localized("Anahtar yalnızca bu telefonda durur. Yazdığını bir daha göstermem.") }

    /// How the key stands, in a few words.
    var standing: String {
        if isBusy, hasKey { return localized("Anahtar kontrol ediliyor") }
        return switch trouble {
        case nil: !hasKey ? localized("Anahtar yok") : model == nil ? localized("Bir model seç") : localized("Anahtarın çalışıyor")
        case .refused: localized("Anahtar kabul edilmedi")
        case .noCredit: localized("Kullanılabilir bakiye yok")
        case .dayLimit: localized("Düşünme sınırı")
        case .offline: localized("Sağlayıcıya ulaşılamıyor")
        case .other: localized("Şu an düşünemiyorum")
        }
    }

    /// What today has cost, of how much it may.
    var usedWords: String { usedToday.map { localized("Bugün \(Self.money($0)) kullandın, sınır \(Self.money(dayLimit))") } ?? localized("Bugün ne harcadığımı okuyamıyorum, o yüzden ücretli düşünmüyorum.") }

    /// What is wrong and what the owner can do about it.
    var troubleWords: String? {
        return switch trouble {
        case nil: nil
        case .refused: hasKey ? localized("\(house.company) bu anahtarı kabul etmedi. Anahtarı silip yenisini yaz.") : localized("\(house.company) bu anahtarı kabul etmedi. Doğrusunu yazıp yeniden dene.")
        case .noCredit: localized("\(house.company) hesabında kullanılabilir bakiye yok. Sağlayıcının sayfasından bakiyene bak.")
        case .dayLimit: localized("Düşünme isteyen işleri şimdi yapamıyorum; düşünmeden olanları yine yaparım. Sınırı aşağıdan büyütebilirsin.")
        case .offline: localized("Sağlayıcıya ulaşamadım, sebebi bende de görünmüyor. İnternet bağlantına bakıp yeniden dene.")
        case let .other(words): words
        }
    }

    /// What reaching a limit means, beside the steps.
    var limitsNote: String { localized("Sınıra ulaşan istek orada biter; o ana kadar yapılanlar yapılmış kalır.") }

    /// Where a key is made, while there is none.
    var consoleLine: String { localized("Anahtar \(house.console) sayfasında yapılır.") }

    /// What goes where.
    var facts: [Fact] {
        let words = Fact(.globe, localized("Söylediklerin, okuduğum sayfalar ve gerekirse ekranın görüntüsü telefondan doğrudan \(house.toCompany) gider. Parola ve kart göndermem, kodu yalnızca sen istersen."))
        // for whom no price is known, the engine reckons with that of the dearest Claude
        let others = [Fact(.shield, localized("Tam yetki vermediysen geri alınamayan her adımı sana sorarım; onları kendi başına tartabilen yalnızca Claude.")), Fact(.bolt, localized("Ücreti tahmin ederek sınırlarım, gerçek tutarı \(house.company) hesabında görürsün."))]
        return house.isClaude ? [words] : [words] + others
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

    /// Cents as dollars: 250 is "2,50 $", with a comma, and "$2.50" in English.
    static func money(_ cents: Int) -> String {
        if Language.now == .english { return (Decimal(cents) / 100).formatted(.currency(code: "USD").locale(Language.now.locale)) }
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
    let choose: (KeyHouse) -> Void
    let setEffort: (ThinkingEffort?) -> Void
    /// Opens the page of the provider where a key is made. What exactly opens is the app's to decide.
    let openConsole: () -> Void
    /// The chosen step, in cents.
    let setRequestLimit: (Int) -> Void
    let setDayLimit: (Int) -> Void

    public init(keepKey: @escaping () -> Void, dropKey: @escaping () -> Void, choose: @escaping (KeyHouse) -> Void, setEffort: @escaping (ThinkingEffort?) -> Void, openConsole: @escaping () -> Void, setRequestLimit: @escaping (Int) -> Void, setDayLimit: @escaping (Int) -> Void) {
        self.keepKey = keepKey
        self.dropKey = dropKey
        self.choose = choose
        self.setEffort = setEffort
        self.openConsole = openConsole
        self.setRequestLimit = setRequestLimit
        self.setDayLimit = setDayLimit
    }

    /// For a picture, which nobody can press.
    public static let none = OwnKeyActions(keepKey: {}, dropKey: {}, choose: { _ in }, setEffort: { _ in }, openConsole: {}, setRequestLimit: { _ in }, setDayLimit: { _ in })
}
