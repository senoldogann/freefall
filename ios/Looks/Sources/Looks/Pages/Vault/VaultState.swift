import Foundation


/// What can be kept in the vault. Which parts it has follows from that.
public enum VaultKind: String, CaseIterable, Codable, Hashable, Sendable {
    case login, address, phone, plate, sizes

    public struct Part: Hashable, Sendable {
        /// As the owner reads it, and as whoever thinks names it.
        public let name: String
        /// Not even he sees it while he writes, and it goes into fields for passwords only.
        public let isSecret: Bool
    }

    /// An entry keeps the names under which it was written, whatever the language is by now: whether a part is a secret hangs on its name. `kept` is empty for a new one.
    public func parts(like kept: [String]) -> [Part] {
        let written = [Language.turkish, .english].map(parts(in:)).first { parts in Set(kept).isSubset(of: parts.map(\.name)) }
        return kept.isEmpty ? parts(in: .now) : written ?? parts(in: .now)
    }

    private func parts(in language: Language) -> [Part] {
        let names: [(turkish: String, english: String)] = switch self {
        case .login: [("kullanıcı adı", "username"), ("parola", "password")]
        case .address: [("sokak", "street"), ("posta kodu", "postal code"), ("şehir", "city")]
        case .phone: [("numara", "number")]
        case .plate: [("plaka", "license plate")]
        case .sizes: [("üst beden", "top size"), ("alt beden", "bottom size"), ("ayakkabı", "shoe size")]
        }
        return names.map { Part(name: language == .turkish ? $0.turkish : $0.english, isSecret: $0.turkish == "parola") }
    }

    var title: String {
        switch self {
        case .login: localized("Giriş")
        case .address: localized("Adres")
        case .phone: localized("Telefon")
        case .plate: localized("Plaka")
        case .sizes: localized("Bedenler")
        }
    }

    var glyph: Glyph {
        switch self {
        case .login: .key
        case .address: .house
        case .phone: .phone
        case .plate: .car
        case .sizes: .shirt
        }
    }
}

/// An entry as the pages show it: never a value, nor how long one is.
public struct VaultEntry: Identifiable, Hashable, Sendable {
    public let id: String
    public let kind: VaultKind
    public let name: String
    /// The site or app to which alone a login goes, for the eye. Nil for his own data.
    public let place: String?
    /// The names of the parts that are kept.
    public let parts: [String]

    public init(id: String, kind: VaultKind, name: String, place: String?, parts: [String]) {
        self.id = id
        self.kind = kind
        self.name = name
        self.place = place
        self.parts = parts
    }
}

/// The pages behind "Kasa".
public enum VaultPlace: Hashable, Sendable {
    case add, new(VaultKind), entry(String), edit(String)
}

/// What he writes on the page of an entry. What is kept already is not shown there, and what he leaves empty stays as it is.
public struct VaultDraft: Equatable, Sendable {
    public var name: String
    public var place: String
    /// By the names of the parts.
    public var values: [String: String]

    public init(name: String, place: String, values: [String: String]) {
        self.name = name
        self.place = place
        self.values = values
    }
}

/// What he agrees to with his face.
public struct VaultRequest: Hashable, Sendable {
    public let question: String
    /// Where it is written, as the phone has read it.
    public let place: String
    public let parts: String
    /// In the owner's own words.
    public let request: String

    public init(question: String, place: String, parts: String, request: String) {
        self.question = question
        self.place = place
        self.parts = parts
        self.request = request
    }
}

extension String {
    /// "kullanıcı adı" at the beginning of a row.
    var asTitle: String { prefix(1).uppercased(with: Language.now.locale) + dropFirst() }
    /// An address too long for its line is broken after a dot, not in the middle of a name.
    var breakingAtDots: String { replacing(".", with: ".\u{200B}") }
}
