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

    public var parts: [Part] {
        switch self {
        case .login: [Part(name: "kullanıcı adı", isSecret: false), Part(name: "parola", isSecret: true)]
        case .address: ["sokak", "posta kodu", "şehir"].map { Part(name: $0, isSecret: false) }
        case .phone: [Part(name: "numara", isSecret: false)]
        case .plate: [Part(name: "plaka", isSecret: false)]
        case .sizes: ["üst beden", "alt beden", "ayakkabı"].map { Part(name: $0, isSecret: false) }
        }
    }

    var title: String {
        switch self {
        case .login: "Giriş"
        case .address: "Adres"
        case .phone: "Telefon"
        case .plate: "Plaka"
        case .sizes: "Bedenler"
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
    /// "kullanıcı adı" at the beginning of a row, in Turkish letters.
    var asTitle: String { prefix(1).uppercased(with: .init(identifier: "tr_TR")) + dropFirst() }
    /// An address too long for its line is broken after a dot, not in the middle of a name.
    var breakingAtDots: String { replacing(".", with: ".\u{200B}") }
}
