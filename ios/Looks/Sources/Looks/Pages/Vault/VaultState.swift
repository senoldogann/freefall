/// How freely an entry of the vault may be used.
public enum VaultStep: Hashable, Sendable, CaseIterable {
    /// One approval with his face for each job; a card one for each purchase.
    case face
    /// Without his face, but only in a plan that he approved with it.
    case planned

    /// The same words in the list and where it is chosen.
    var title: String {
        switch self {
        case .face: "Hep sorarım"
        case .planned: "Planlı işte sormam"
        }
    }
}

/// An entry as its list shows it: never a value, a last digit or a length.
public struct VaultEntry: Identifiable, Hashable, Sendable {
    public let name: String
    /// Where it belongs, or what it is.
    public let detail: String?
    public let glyph: Glyph?
    public let step: VaultStep?

    public var id: String { name }

    /// Without a sign it is shown with its first letter.
    public init(_ name: String, detail: String?, glyph: Glyph?, step: VaultStep?) {
        self.name = name
        self.detail = detail
        self.glyph = glyph
        self.step = step
    }
}

/// The open vault.
public struct VaultState: Sendable {
    public let cards: [VaultEntry]
    public let logins: [VaultEntry]
    /// How many logins there are beside those that are shown.
    public let otherLogins: Int
    public let locked: [VaultEntry]
    /// What Claude may know, too.
    public let known: [VaultEntry]
    public let lastUse: String

    public init(cards: [VaultEntry], logins: [VaultEntry], otherLogins: Int, locked: [VaultEntry], known: [VaultEntry], lastUse: String) {
        self.cards = cards
        self.logins = logins
        self.otherLogins = otherLogins
        self.locked = locked
        self.known = known
        self.lastUse = lastUse
    }
}

/// A purchase that waits for the owner. The phone read shop, goods and amount from the page itself.
public struct VaultPurchase: Hashable, Sendable {
    public struct Good: Hashable, Sendable {
        public let name: String
        public let price: String

        public init(name: String, price: String) {
            self.name = name
            self.price = price
        }
    }

    public let shop: String
    public let place: String
    public let amount: String
    public let goods: [Good]
    public let card: String
    /// The last four digits, as on a receipt. They are kept beside the name, because they are shown before his face was seen.
    public let cardEnding: String
    public let address: String
    public let street: String
    /// In the owner's own words.
    public let request: String

    public init(shop: String, place: String, amount: String, goods: [Good], card: String, cardEnding: String, address: String, street: String, request: String) {
        self.shop = shop
        self.place = place
        self.amount = amount
        self.goods = goods
        self.card = card
        self.cardEnding = cardEnding
        self.address = address
        self.street = street
        self.request = request
    }
}

/// A login that waits for the owner.
public struct VaultSignIn: Hashable, Sendable {
    public let question: String
    public let place: String
    /// In the owner's own words.
    public let request: String

    public init(question: String, place: String, request: String) {
        self.question = question
        self.place = place
        self.request = request
    }
}
