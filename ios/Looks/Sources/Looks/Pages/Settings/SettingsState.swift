/// The pages behind "Ayarlar".
public enum SettingsPlace: Hashable, Sendable {
    case outside, setup, pairing, ownKey, appearance, voice, brain, memory, trust, vault, buttons, permissions, alarms, plans
}

/// All that the page "Ayarlar" shows, as a plain value.
public struct SettingsState: Equatable, Sendable {
    public var connection: Connection
    public var look: Look.ID
    /// Whether results are said aloud.
    public var isLoud: Bool
    /// The name of the voice that says them.
    public var voice: String
    /// Who thinks. Nil until the Mac has told.
    public var brain: String?
    public var remembered: Int
    public var asking: Asking
    /// Whether a frame shows where something is pressed.
    public var showsTouches: Bool
    public var permissions: [PermissionState]
    /// The next one first.
    public var alarms: AlarmListing<ForLater>
    /// In the order of the Mac.
    public var plans: PlanListing

    public init(
        connection: Connection, look: Look.ID, isLoud: Bool, voice: String, brain: String?, remembered: Int, asking: Asking, showsTouches: Bool,
        permissions: [PermissionState], alarms: AlarmListing<ForLater>, plans: PlanListing
    ) {
        self.connection = connection
        self.look = look
        self.isLoud = isLoud
        self.voice = voice
        self.brain = brain
        self.remembered = remembered
        self.asking = asking
        self.showsTouches = showsTouches
        self.permissions = permissions
        self.alarms = alarms
        self.plans = plans
    }
}

/// Whether the Mac is there, and what will be left of that outside.
public struct Connection: Equatable, Sendable {
    public enum Outside: Equatable, Sendable {
        /// Freefall's own tunnel works, on mobile data as well.
        case everywhere
        /// It is switched on and still on its way.
        case preparing
        /// It is switched on, but the owner has to do something first.
        case incomplete
        /// The Mac is reached through a private network such as Tailscale's.
        case throughNetwork
        /// Only while both are in the same Wi-Fi.
        case onlyAtHome
    }

    public var isMacThere: Bool
    /// The owner wants no Mac, so that none is there is as it should be.
    public var isAlone: Bool
    public var outside: Outside

    public init(isMacThere: Bool, isAlone: Bool, outside: Outside) {
        self.isMacThere = isMacThere
        self.isAlone = isAlone
        self.outside = outside
    }

    /// Made of what the page "Dışarıda" shows, so that the two pages cannot disagree.
    public init(_ state: OutsideState) {
        isMacThere = state.isMacThere
        isAlone = state.isAlone
        outside = switch state.power {
        case .off, .turningOff: state.hasOtherNetwork ? .throughNetwork : .onlyAtHome
        case .turningOn: .preparing
        case .on: state.isReady ? .everywhere : state.isWaitingForOwner ? .incomplete : .preparing
        }
    }

    /// Whether nothing is missing for what he wants.
    var isWell: Bool { isAlone ? outside == .everywhere : isMacThere }

    var title: String { isAlone ? localized("Mac olmadan çalışıyorum") : isMacThere ? localized("Mac'ine bağlı") : localized("Mac'ine bağlı değil") }

    /// What the owner can do about it, or else what he can count on.
    var detail: String {
        if isAlone { return outside == .everywhere ? localized("Her şeyi bu telefon yapıyor") : localized("“Dışarıda” sayfasında eksik var") }
        return switch (isMacThere, outside) {
        case (true, .everywhere): localized("Dışarıda da çalışırım")
        case (true, .preparing), (true, .incomplete): localized("Dışarısı için henüz hazır değil")
        case (true, .throughNetwork): localized("Dışarıda Tailscale üzerinden ulaşırım")
        case (true, .onlyAtHome): localized("Yalnızca aynı Wi-Fi'de çalışırım")
        case (false, .everywhere), (false, .throughNetwork): localized("Mac'inin açık olması yeter")
        case (false, _): localized("Mac'in açık ve aynı Wi-Fi'de olmalı")
        }
    }

    /// What is missing for working outside.
    var advice: String? { outside == .onlyAtHome && !isAlone ? localized("Dışarıda da çalışayım istersen Mac'ine Tailscale kur, sonra “Dışarıda” sayfasından aç.") : nil }

    /// How Freefall's own tunnel is doing, which is not the only way outside.
    var row: RowLabel {
        let label = RowLabel(localized("Dışarıda")).sign(.place)
        return switch outside {
        case .everywhere: label.value(localized("Açık"))
        case .preparing: label.value(localized("Hazırlanıyor"))
        case .incomplete: label.urgent(localized("Eksik var"))
        case .throughNetwork, .onlyAtHome: label.value(localized("Kapalı"))
        }
    }
}

/// How much Freefall asks before it does something.
public struct Asking: Equatable, Sendable {
    let mode: String
    /// Nothing is asked at the moment.
    let isFullTrust: Bool

    public init(mode: String, isFullTrust: Bool) {
        self.mode = mode
        self.isFullTrust = isFullTrust
    }
}

/// Something iOS lets Freefall do only if the owner agrees.
public struct PermissionState: Identifiable, Equatable, Sendable {
    public enum Answer: Equatable, Sendable {
        case given
        /// iOS still shows its question.
        case open
        /// iOS asks only once; from then on the switch is in its settings.
        case refused
    }

    public let id: String
    public let title: String
    let glyph: Glyph
    let answer: Answer

    public init(id: String, title: String, glyph: Glyph, answer: Answer) {
        self.id = id
        self.title = title
        self.glyph = glyph
        self.answer = answer
    }
}

extension [PermissionState] {
    /// "4 iznin 2'si verildi"
    var summary: String {
        let given = count { $0.answer == .given }
        return Language.now == .turkish ? "\(count) iznin \(given)'\(Self.endings[given % 10]) verildi" : "\(given) of \(count) allowed"
    }

    /// "Of them", which follows the sound of the last digit. There are fewer than ten.
    private static let endings = ["ı", "i", "si", "ü", "ü", "i", "sı", "si", "i", "u"]
}

/// An alarm or a plan: something that will happen later.
public struct ForLater: Identifiable, Equatable, Sendable {
    public let id: String
    public let title: String
    let detail: String?

    /// Similar names or times must not make two destructive confirmations look the same.
    public var confirmation: String {
        guard let detail, !detail.isEmpty else { return title }
        return "\(title)\n\(detail)"
    }

    public init(id: String, title: String, detail: String?) {
        self.id = id
        self.title = title
        self.detail = detail
    }
}

/// What the owner can do on the page "Ayarlar" besides going on to another one.
@MainActor
public struct SettingsActions {
    /// Has iOS ask, or opens its settings if it was refused.
    let allow: (PermissionState) -> Void
    let showTouches: (Bool) -> Void

    public init(allow: @escaping (PermissionState) -> Void, showTouches: @escaping (Bool) -> Void) {
        self.allow = allow
        self.showTouches = showTouches
    }

    /// For a picture, which nobody can press.
    public static let none = SettingsActions(allow: { _ in }, showTouches: { _ in })
}
