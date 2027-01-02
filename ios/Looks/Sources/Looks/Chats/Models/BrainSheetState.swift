import Foundation

/// Identifies one model belonging to one provider.
public struct BrainModelKey: Hashable, Codable, Sendable {
    public let providerID: String
    public let modelID: String

    public init(providerID: String, modelID: String) {
        self.providerID = providerID
        self.modelID = modelID
    }
}

/// One model the owner can choose in `BrainSheet`.
public struct BrainChoice: Identifiable, Equatable, Sendable {
    public let id: String
    public let providerID: String
    public let name: String
    /// Short quiet line below the name, such as "Mac'inde ücretsiz". Nil for most models.
    public let note: String?
    public let isRecommended: Bool
    /// Only the thinking levels this model actually supports.
    public let efforts: [ThinkingEffort]

    public var key: BrainModelKey { BrainModelKey(providerID: providerID, modelID: id) }

    public init(id: String, providerID: String, name: String, note: String?, isRecommended: Bool, efforts: [ThinkingEffort]) {
        self.id = id
        self.providerID = providerID
        self.name = name
        self.note = note
        self.isRecommended = isRecommended
        self.efforts = efforts
    }
}

/// One provider shown in the rail of `BrainSheet`.
public struct BrainProvider: Identifiable, Equatable, Sendable {
    public enum Access: Equatable, Sendable {
        /// Ready to ask right now.
        case ready
        /// No key yet; stands quiet in the rail and leads to where one gives it.
        case needsKey
    }

    public let id: String
    public let name: String
    /// Tells two with the same mark apart in the rail, such as "API".
    public let tag: String?
    public let access: Access
    public let models: [BrainChoice]
    /// Why there is nothing to choose, or that it is on its way.
    public let note: String?

    public init(id: String, name: String, tag: String? = nil, access: Access, models: [BrainChoice], note: String? = nil) {
        self.id = id
        self.name = name
        self.tag = tag
        self.access = access
        self.models = models
        self.note = note
    }
}

/// Which item in the left rail of `BrainSheet` is open.
public enum BrainRail: Hashable, Sendable {
    case favorites
    case provider(String)
}

/// On or off for working without the Mac.
public enum AloneChoice: Hashable, Sendable {
    case off
    case on
}

/// Whether "Mac olmadan çalış" can be switched in `BrainSheet`, or why it cannot right now.
public enum BrainAlone: Equatable, Sendable {
    case switchable(AloneChoice)
    case locked(String)
}

/// All that the sheet of models shows, as a plain value.
public struct BrainSheetState: Equatable, Sendable {
    public var providers: [BrainProvider]
    public var selected: BrainModelKey?
    public var favorites: Set<BrainModelKey>
    public var rail: BrainRail
    public var search: String
    /// How much to think. Nil means automatic.
    public var effort: ThinkingEffort?
    /// Whether that can be left to whoever asks. A Mac always says how much.
    public var hasAutomaticEffort: Bool
    /// Why nothing can be chosen now. Nil if everything can.
    public var hold: String?
    public var trust: TrustMode
    /// When full trust ends, in words. Nil unless `trust == .full`.
    public var fullTrustEnd: String?
    public var alone: BrainAlone

    public init(
        providers: [BrainProvider],
        selected: BrainModelKey?,
        favorites: Set<BrainModelKey>,
        rail: BrainRail,
        search: String,
        effort: ThinkingEffort?,
        hasAutomaticEffort: Bool = true,
        hold: String? = nil,
        trust: TrustMode,
        fullTrustEnd: String?,
        alone: BrainAlone
    ) {
        self.providers = providers
        self.selected = selected
        self.favorites = favorites
        self.rail = rail
        self.search = search
        self.effort = effort
        self.hasAutomaticEffort = hasAutomaticEffort
        self.hold = hold
        self.trust = trust
        self.fullTrustEnd = fullTrustEnd
        self.alone = alone
    }

    public var isSearching: Bool { !Finding.words(of: search).isEmpty }

    public func provider(id: String) -> BrainProvider? {
        providers.first { $0.id == id }
    }

    /// All models belonging to providers that are ready to use, in provider order.
    public var readyModels: [BrainChoice] {
        providers.filter { $0.access == .ready }.flatMap(\.models)
    }

    /// The currently selected model, if it exists among ready providers.
    public var selectedChoice: BrainChoice? {
        guard let selected else { return nil }
        return readyModels.first { $0.key == selected }
    }

    /// Thinking efforts offered by the currently selected model.
    public var availableEfforts: [ThinkingEffort] {
        selectedChoice?.efforts ?? []
    }

    /// Effective effort shown in the picker: falls back to automatic when the chosen effort is not supported by this model.
    public var effectiveEffort: ThinkingEffort? {
        guard let effort, availableEfforts.contains(effort) else { return nil }
        return effort
    }

    /// The levels from which he chooses, and automatic where there is that.
    public var effortChoices: [ThinkingEffort?] { (hasAutomaticEffort ? [nil] : []) + availableEfforts }

    /// The provider currently selected in the rail, or nil on favorites.
    public var activeProvider: BrainProvider? {
        guard case let .provider(id) = rail else { return nil }
        return provider(id: id)
    }

    /// Models shown in the main column for the current rail or search query.
    public var visibleModels: [BrainChoice] {
        let words = Finding.words(of: search)
        if !words.isEmpty {
            let namesByProvider = Dictionary(uniqueKeysWithValues: providers.map { ($0.id, $0.name) })
            let matched = readyModels.filter { model in
                let providerName = namesByProvider[model.providerID] ?? ""
                let haystack = Finding.plain("\(model.name) \(model.id) \(providerName)")
                return words.allSatisfy(haystack.contains)
            }
            // favourites rise to the top of search results while keeping relative order within each bucket
            return matched.filter { favorites.contains($0.key) } + matched.filter { !favorites.contains($0.key) }
        }
        switch rail {
        case .favorites:
            return readyModels.filter { favorites.contains($0.key) }
        case let .provider(id):
            guard let provider = provider(id: id), provider.access == .ready else { return [] }
            return provider.models
        }
    }

    /// Whether each row shows its provider's mark (in favorites and search, where models come from several providers).
    public var showsProviderOnRows: Bool {
        isSearching || rail == .favorites
    }

    /// Whether the currently selected model is outside the currently displayed list, so the options header names it.
    public var showsSelectedInOptionsHeader: Bool {
        guard let selected else { return false }
        return !visibleModels.contains { $0.key == selected }
    }
}

/// What the owner can do in `BrainSheet`.
@MainActor
public struct BrainSheetActions {
    public let selectRail: (BrainRail) -> Void
    /// Takes the model at once without closing the sheet.
    public let selectModel: (BrainModelKey) -> Void
    public let toggleFavorite: (BrainModelKey) -> Void
    public let setEffort: (ThinkingEffort?) -> Void
    public let setTrust: (TrustMode) -> Void
    public let endFullTrust: () -> Void
    public let setAlone: (AloneChoice) -> Void
    /// Opens the page where the owner gives a key for a provider that has none yet.
    public let openKeySetup: (String) -> Void
    public let search: (String) -> Void

    public init(
        selectRail: @escaping (BrainRail) -> Void,
        selectModel: @escaping (BrainModelKey) -> Void,
        toggleFavorite: @escaping (BrainModelKey) -> Void,
        setEffort: @escaping (ThinkingEffort?) -> Void,
        setTrust: @escaping (TrustMode) -> Void,
        endFullTrust: @escaping () -> Void,
        setAlone: @escaping (AloneChoice) -> Void,
        openKeySetup: @escaping (String) -> Void,
        search: @escaping (String) -> Void
    ) {
        self.selectRail = selectRail
        self.selectModel = selectModel
        self.toggleFavorite = toggleFavorite
        self.setEffort = setEffort
        self.setTrust = setTrust
        self.endFullTrust = endFullTrust
        self.setAlone = setAlone
        self.openKeySetup = openKeySetup
        self.search = search
    }

    public static let none = BrainSheetActions(
        selectRail: { _ in }, selectModel: { _ in }, toggleFavorite: { _ in },
        setEffort: { _ in }, setTrust: { _ in }, endFullTrust: {},
        setAlone: { _ in }, openKeySetup: { _ in }, search: { _ in }
    )
}
