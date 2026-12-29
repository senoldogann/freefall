import Foundation

/// Somebody who can think for Freefall, and on what terms.
public struct BrainOffer: Identifiable, Hashable, Sendable {
    public enum Terms: Hashable, Sendable {
        /// With a plan that is paid for already.
        case plan
        /// With a key of the owner's, paid by use.
        case key
        /// On the owner's Mac.
        case onMac
    }

    public let id: String
    let name: String
    /// The name for "to whom", as in "OpenAI'ye".
    let toWhom: String
    let terms: Terms
    /// Only Claude is trusted to judge what may be done without asking.
    let isClaude: Bool

    public init(id: String, name: String, toWhom: String, terms: Terms, isClaude: Bool) {
        self.id = id
        self.name = name
        self.toWhom = toWhom
        self.terms = terms
        self.isClaude = isClaude
    }

    /// What it costs, and where the words go.
    var promise: String {
        switch terms {
        case .plan: localized("Ek ücret yok, sözlerin \(toWhom) gider")
        case .key: localized("Kullandıkça ödersin, sözlerin \(toWhom) gider")
        case .onMac: localized("Mac'indeki modeller ücretsiz; adı “cloud” ile bitenler dışarı gönderir")
        }
    }

    /// Whether this model works on the servers of somebody else.
    func sendsAway(to model: BrainModel) -> Bool { terms != .onMac || model.isInCloud }

    /// What the owner should know before he takes this one, because the others of the same kind are different.
    func warning(about model: BrainModel) -> String? {
        terms == .onMac && model.isInCloud ? localized("\(name) sunucularında çalışır, kullandıkça ödersin") : nil
    }

    func price(of model: BrainModel) -> String {
        switch terms {
        case .plan: localized("aboneliğinle")
        case .key: localized("kullandıkça ödersin")
        case .onMac: model.isInCloud ? localized("kullandıkça ödersin") : localized("ücretsiz")
        }
    }
}

public struct BrainModel: Identifiable, Hashable, Sendable {
    public let id: String
    let name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }

    /// Ollama calls those on its own servers "…:cloud" or "…-cloud".
    var isInCloud: Bool { id.hasSuffix(":cloud") || id.hasSuffix("-cloud") }
}

/// How a model did with some small jobs on invented screens.
public struct BrainTrial: Hashable, Sendable {
    let right: Int
    let of: Int
    /// Until its first step.
    let seconds: Double

    public init(right: Int, of: Int, seconds: Double) {
        self.right = right
        self.of = of
        self.seconds = seconds
    }

    var isPerfect: Bool { right >= of }
    var result: String { localized("\(of) işten \(right) doğru") }
    var speed: String { localized("İlk adıma kadar \(seconds.formatted(.number.precision(.fractionLength(1)).locale(Language.now.locale))) sn") }

    var label: RowLabel {
        let label = RowLabel(localized("Sınav"))
        return (isPerfect ? label.value(result) : label.urgent(result)).detail(speed)
    }
}

/// All that the page "Beyin" shows.
public struct BrainState: Equatable, Sendable {
    /// Who thinks now.
    public struct Used: Equatable, Sendable {
        let offer: BrainOffer
        let model: BrainModel
        /// Nil: it was not examined.
        let trial: BrainTrial?

        public init(offer: BrainOffer, model: BrainModel, trial: BrainTrial?) {
            self.offer = offer
            self.model = model
            self.trial = trial
        }

        var summary: String { "\(model.name), \(offer.price(of: model))" }
        var destination: String { offer.sendsAway(to: model) ? localized("\(offer.toWhom) gider") : localized("Mac'inde kalır") }
    }

    public struct Row: Identifiable, Equatable, Sendable {
        /// What is worth knowing about it besides its terms, the most pressing only.
        public enum Standing: Equatable, Sendable {
            case trouble, busy, hasKey, nothing
            case examined(BrainTrial)
        }

        let offer: BrainOffer
        let standing: Standing
        public var id: String { offer.id }

        public init(offer: BrainOffer, standing: Standing) {
            self.offer = offer
            self.standing = standing
        }

        var label: RowLabel {
            let label = RowLabel(offer.name).detail(offer.promise)
            return switch standing {
            case .trouble: label.urgent(localized("Sorun var"))
            case .busy: label.value(localized("Bekliyorum"))
            case .examined(let trial): label.value(trial.result)
            case .hasKey: label.value(localized("Anahtarı var"))
            case .nothing: label
            }
        }
    }

    let isMacThere: Bool
    /// Nil until the Mac has told.
    let used: Used?
    /// Everybody, in the order of the page.
    let rows: [Row]

    public init(isMacThere: Bool, used: Used?, rows: [Row]) {
        self.isMacThere = isMacThere
        self.used = used
        self.rows = rows
    }

    /// Those that could think instead.
    func others(with terms: BrainOffer.Terms) -> [Row] { rows.filter { $0.offer.terms == terms && $0.id != used?.offer.id } }
}

/// The page of one that can think.
public struct BrainPlace: Hashable, Sendable {
    /// Of the `BrainOffer`.
    public let id: String
}

/// The page with all models of one that can think.
public struct ModelsPlace: Hashable, Sendable {}
