/// All that the page of one that can think shows.
public struct ProviderState: Equatable, Sendable {
    public enum Key: Equatable, Sendable {
        case notNeeded, missing
        /// Its last characters.
        case kept(end: String)
    }

    /// The one thing that brings the owner further.
    enum Step: Equatable { case giveKey, wait, examine, use, nothing }

    let offer: BrainOffer
    let key: Key
    /// It is being asked right now.
    let isBusy: Bool
    let models: [BrainModel]
    /// The one this page is about.
    let model: BrainModel?
    /// How that one did.
    let trial: BrainTrial?
    /// The one that thinks now, if it is of this provider.
    let used: BrainModel?
    let trouble: String?
    let isMacThere: Bool

    public init(
        offer: BrainOffer, key: Key, isBusy: Bool, models: [BrainModel], model: BrainModel?, trial: BrainTrial?, used: BrainModel?, trouble: String?, isMacThere: Bool
    ) {
        self.offer = offer
        self.key = key
        self.isBusy = isBusy
        self.models = models
        self.model = model
        self.trial = trial
        self.used = used
        self.trouble = trouble
        self.isMacThere = isMacThere
    }

    var step: Step {
        if isBusy { return .wait }
        if key == .missing { return .giveKey }
        guard let model else { return .nothing }
        if trial == nil { return .examine }
        return model == used ? .nothing : .use
    }

    /// What choosing it means for the owner.
    var facts: [Fact] {
        let screened = localized("Parola, kart ve kodları göndermem.")
        let terms: [Fact] = switch offer.terms {
        case .plan:
            [Fact(.globe, localized("Söylediklerin ve ekranındaki yazılar \(offer.toWhom) gider. \(screened)")), Fact(.check, localized("Aboneliğinle çalışır, ek ücret yok."))]
        case .key:
            [
                Fact(.globe, localized("Söylediklerin ve ekranındaki yazılar \(offer.name) sunucularına gider. \(screened)")),
                Fact(.bolt, localized("Kullandıkça \(offer.name) hesabından ödersin. Hızlı olmak için cümlen bitmeden de sorarım.")),
            ]
        case .onMac:
            [
                Fact(.mac, localized("Mac'indeki modellerle hiçbir şey dışarı çıkmaz.")),
                Fact(.globe, localized("Adı “cloud” ile bitenler \(offer.name) sunucularında çalışır: yazılar oraya gider, kullandıkça ödersin.")),
            ]
        }
        return offer.isClaude ? terms : terms + [Fact(.shield, localized("Bu beyinle geri alınamayan her adımda sana sorarım."))]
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
}

/// What the owner can do on that page. The app asks first where something is lost or goes wrong.
@MainActor
public struct ProviderActions {
    /// Checks the key that was typed, and keeps it.
    let keepKey: () -> Void
    let dropKey: () -> Void
    /// Opens the page where one gets a key.
    let getKey: () -> Void
    let examine: () -> Void
    let use: () -> Void

    public init(keepKey: @escaping () -> Void, dropKey: @escaping () -> Void, getKey: @escaping () -> Void, examine: @escaping () -> Void, use: @escaping () -> Void) {
        self.keepKey = keepKey
        self.dropKey = dropKey
        self.getKey = getKey
        self.examine = examine
        self.use = use
    }

    /// For a picture, which nobody can press.
    public static let none = ProviderActions(keepKey: {}, dropKey: {}, getKey: {}, examine: {}, use: {})
}
