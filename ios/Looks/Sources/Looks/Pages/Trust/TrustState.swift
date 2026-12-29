/// The page behind "Ne kadar sorayım?".
public enum TrustPlace: Hashable, Sendable { case table }

/// How much Freefall may do without asking.
public enum TrustMode: String, Codable, CaseIterable, Hashable, Identifiable, Sendable {
    case ask, smart, full

    public var id: Self { self }

    public var name: String {
        switch self {
        case .ask: localized("Her adımda sor")
        case .smart: localized("Akıllı")
        case .full: localized("Tam yetki")
        }
    }

    /// The same above a narrow column.
    var shortName: String { self == .ask ? localized("Her adımda") : name }

    /// What the owner can count on in this mode; `rule` in mac/src/core/guard.rs keeps it.
    var promise: String {
        switch self {
        case .ask: localized("Geri alınamayan ya da başkasını ilgilendiren her adımda sorarım.")
        case .smart: localized("Açıkça istediğini yaparım, emin değilsem sorarım.")
        case .full: localized("Ödeme, yeni hesap ve bağlantı kesme dışında istediğini sormadan yaparım.")
        }
    }
}

/// How long full trust lasts.
public enum TrustSpan: CaseIterable, Hashable, Sendable {
    case halfHour, today, open

    var name: String {
        switch self {
        case .halfHour: localized("30 dakika")
        case .today: localized("Bugün bitene kadar")
        case .open: localized("Ben bitirene kadar")
        }
    }
}

/// Steps with a consequence, in the kinds in which the modes differ. It says what `rule` in mac/src/core/guard.rs does.
enum RiskyStep: CaseIterable, Identifiable {
    case reaching, showing, binding

    enum Answer { case asks, asksIfUnsure, goesAhead }

    var id: Self { self }

    var name: String {
        switch self {
        case .reaching: localized("Mesaj, arama, silme")
        case .showing: localized("Paylaşma, uygulama kurma")
        case .binding: localized("Ödeme, yeni hesap, bağlantı kesme")
        }
    }

    func answer(in mode: TrustMode) -> Answer {
        switch (self, mode) {
        case (.binding, _), (_, .ask), (.showing, .smart): .asks
        case (.reaching, .smart): .asksIfUnsure
        case (_, .full): .goesAhead
        }
    }

    /// For VoiceOver and for letters that leave no room for columns.
    var spoken: String { TrustMode.allCases.map { "\($0.name): \(answer(in: $0).words)" }.joined(separator: "\n") }
}

extension RiskyStep.Answer {
    var words: String {
        switch self {
        case .asks: localized("Sorarım")
        case .asksIfUnsure: localized("Emin değilsem")
        case .goesAhead: localized("Sormam")
        }
    }
}

/// All that the page "Ne kadar sorayım?" shows.
public struct TrustState: Equatable, Sendable {
    let mode: TrustMode
    /// When full trust ends, on the clock. Nil: when the owner ends it.
    let end: String?
    /// Whether a request said to the locked phone may open it.
    let opensWhenAsked: Bool

    public init(mode: TrustMode, end: String?, opensWhenAsked: Bool) {
        self.mode = mode
        self.end = end
        self.opensWhenAsked = opensWhenAsked
    }
}

/// What the owner can do on that page.
@MainActor
public struct TrustActions {
    /// Any mode but full trust, which the app gives only to the owner's face.
    let choose: (TrustMode) -> Void
    let giveFullTrust: () -> Void
    let endFullTrust: () -> Void
    let letOpen: (Bool) -> Void

    public init(choose: @escaping (TrustMode) -> Void, giveFullTrust: @escaping () -> Void, endFullTrust: @escaping () -> Void, letOpen: @escaping (Bool) -> Void) {
        self.choose = choose
        self.giveFullTrust = giveFullTrust
        self.endFullTrust = endFullTrust
        self.letOpen = letOpen
    }

    /// For a picture, which nobody can press.
    public static let none = TrustActions(choose: { _ in }, giveFullTrust: {}, endFullTrust: {}, letOpen: { _ in })
}
