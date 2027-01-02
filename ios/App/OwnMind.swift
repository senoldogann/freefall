import Foundation
import Looks
import Observation
import Security

/// Who thinks while the phone works without a Mac: a provider, one of its models, and a key of the owner's. The key lies in the Keychain of this phone
/// and goes from there to the engine alone, which sends it to nobody but its provider.
@MainActor
@Observable
final class OwnMind {
    /// Everything about it but the key.
    struct Choice: Codable, Equatable {
        var provider: Provider
        var model: String?
        /// How much it is to think. Nil: as little as the work needs.
        var effort: ThinkingEffort?
        var requestCents: Int
        var dayCents: Int

        static let first = Choice(provider: .claudeKey, model: nil, effort: nil, requestCents: 50, dayCents: 500)
    }

    /// What the engine says about a key (`freefall_here_models`).
    enum Answer: Equatable {
        /// With how much each can be told to think. One that is missing there is not told.
        case models([String], [String: [ThinkingEffort]])
        case refused(OwnKeyState.Trouble)
    }

    /// What the engine does with a key. It keeps one in memory only.
    struct Engine {
        /// Asks the provider which models this key may use, which costs nothing and shows whether it is right.
        let check: (Provider, Data) async -> Answer
        let keep: (Provider, Data) -> Bool
        /// Takes back the one it has.
        let drop: () -> Void
        /// What today has cost, in cents. Nil if nobody can read it.
        let spent: () -> Int?
        /// Why the provider did not answer the last request, if that is for the owner to mend. Listing the models works without money, so a check does not show it.
        let trouble: () -> OwnKeyState.Trouble?
    }

    /// With each request (`Choice` in engine/src/thinkers.rs).
    struct Wire: Encodable, Equatable {
        let provider: Provider
        let model: String
        let effort: ThinkingEffort?
        let request_cents: Int
        let day_cents: Int
    }

    static let houses: [Provider] = [.claudeKey, .openAI, .gemini, .openRouter, .xai]

    private(set) var choice: Choice { didSet { if choice != oldValue { keepChoice() } } }
    private(set) var hasKey = false
    private(set) var isBusy = false
    /// What the last check of the key ran into.
    private(set) var trouble: OwnKeyState.Trouble?
    /// What the provider offers this key. Empty until it was asked.
    private(set) var models: [String] = []
    private var levels: [String: [ThinkingEffort]] = [:]
    /// For whom a key is kept, and what each of them offers it, for whoever chooses among all of them.
    private(set) var keyed: Set<Provider> = []
    private(set) var offered: [Provider: [String]] = [:]
    private var offeredLevels: [Provider: [String: [ThinkingEffort]]] = [:]
    private(set) var spentToday: Int?
    /// What the last request that needed a thought ran into.
    private var lastTrouble: OwnKeyState.Trouble?

    /// The engine reads what was spent out of the folder of its book, so that has to be open.
    @ObservationIgnored var openBook: () -> Void = {}
    /// A request may be under way with the key that is deleted. It has one of its own until it ends.
    @ObservationIgnored var onDrop: () -> Void = {}
    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let shelf: KeyShelf
    @ObservationIgnored private let defaults: UserDefaults
    private static let place = "ownMind"

    init(engine: Engine, shelf: KeyShelf, defaults: UserDefaults) {
        (self.engine, self.shelf, self.defaults) = (engine, shelf, defaults)
        choice = defaults.data(forKey: Self.place).flatMap { try? JSONDecoder().decode(Choice.self, from: $0) } ?? .first
        look()
    }

    /// Whether anybody can be asked.
    var canThink: Bool { hasKey && choice.model != nil }

    /// The one thing that is wrong, for the page.
    var shownTrouble: OwnKeyState.Trouble? { trouble ?? (hasKey ? lastTrouble : nil) ?? (isDaySpent ? .dayLimit : nil) }

    /// Whether the limit of the day leaves nothing. The engine refuses a little below it, because it has to hold what a question may cost.
    var isDaySpent: Bool { hasKey && (spentToday ?? 0) + Self.leastQuestion >= choice.dayCents }
    private static let leastQuestion = 5

    /// The name of who thinks. Nil if nobody can be asked.
    var shown: String? { canThink ? choice.model.map(Brains.name) : nil }

    /// Finds out how things are, without asking anybody outside. A locked Keychain says nothing about whether there is a key.
    func look() {
        switch shelf.read(choice.provider) {
        case let .found(key):
            hasKey = true
            // the engine tells of a trouble only with the key it came with, and may have none after a start or another provider
            _ = engine.keep(choice.provider, key)
        case .nothing: hasKey = false
        case .refused: break
        }
        (spentToday, lastTrouble) = (engine.spent(), engine.trouble())
    }

    /// Hands the engine the key for one request, and says whom it is to ask. Nil if nobody can be asked.
    func prepare() -> Wire? {
        guard let model = choice.model, case let .found(key) = shelf.read(choice.provider), engine.keep(choice.provider, key) else {
            engine.drop()
            return nil
        }
        return Wire(provider: choice.provider, model: model, effort: choice.effort, request_cents: choice.requestCents, day_cents: choice.dayCents)
    }

    // MARK: for the page

    /// Has the typed key checked, and keeps it only if its provider takes it.
    func keep(typed: String) async {
        let key = Data(typed.trimmingCharacters(in: .whitespacesAndNewlines).utf8), provider = choice.provider
        guard !isBusy, !key.isEmpty else { return }
        (isBusy, trouble) = (true, nil)
        defer { isBusy = false }
        switch await engine.check(provider, key) {
        case let .refused(why): trouble = why
        case let .models(found, levels):
            guard shelf.write(provider, key) else { return trouble = .other(localized("Yeni anahtarı kaydedemedim, eskisi duruyorsa o kullanılıyor. Telefonun kilidini açıp bir daha dene.")) }
            (hasKey, lastTrouble) = (true, nil)
            offer(found, levels)
        }
        spentToday = engine.spent()
    }

    /// Asks once more whether the kept key is still good, and what it may use now.
    func lookAgain() async {
        openBook()
        look()
        let provider = choice.provider
        guard !isBusy, case let .found(key) = shelf.read(provider) else { return }
        // the page stays as it is meanwhile: this may take as long as the network does
        let answer = await engine.check(provider, key)
        // another key may have taken its place meanwhile
        guard choice.provider == provider, !isBusy, shelf.read(provider) == .found(key) else { return }
        switch answer {
        case let .models(found, levels): (trouble, _) = (nil, offer(found, levels))
        case let .refused(why): trouble = why
        }
    }

    func dropKey() {
        guard !isBusy else { return }
        guard shelf.delete(choice.provider) else { return trouble = .other(localized("Anahtarı silemedim, hâlâ kullanılıyor. Telefonun kilidini açıp bir daha dene.")) }
        engine.drop()
        onDrop()
        (hasKey, trouble, models, levels, choice.model, choice.effort) = (false, nil, [], [:], nil, nil)
    }

    func choose(_ provider: Provider) {
        guard !isBusy, provider != choice.provider, Self.houses.contains(provider) else { return }
        engine.drop()
        (choice.provider, choice.model, choice.effort, models, levels, trouble) = (provider, nil, nil, [], [:], nil)
        look()
    }

    /// Asks everybody for whom there is a key what it may use. That costs nothing.
    func lookAround() async {
        look()
        let keys = Self.houses.compactMap { provider in if case let .found(key) = shelf.read(provider) { (provider, key) } else { nil } }
        keyed = Set(keys.map(\.0))
        // the one in use first, because his models are looked at first
        for (provider, key) in keys.sorted(by: { one, _ in one.0 == choice.provider }) {
            if case let .models(found, levels) = await engine.check(provider, key) { (offered[provider], offeredLevels[provider]) = (found, levels) }
        }
    }

    func efforts(of model: String, by provider: Provider) -> [ThinkingEffort] { offeredLevels[provider]?[model] ?? [] }

    /// Somebody else may think from now on.
    func choose(_ model: String, of provider: Provider) {
        guard !isBusy else { return }
        if provider != choice.provider { choose(provider) }
        (models, levels) = (offered[provider] ?? models, offeredLevels[provider] ?? levels)
        choose(model: model)
    }

    /// What the chosen model can be told to think. Empty if it cannot be told, or before the provider was asked.
    var efforts: [ThinkingEffort] { choice.model.flatMap { levels[$0] } ?? [] }

    func choose(model: String) { (choice.model, choice.effort) = (model, choice.effort.flatMap { levels[model]?.contains($0) == true ? $0 : nil }) }
    func choose(effort: ThinkingEffort?) { choice.effort = effort }
    func limit(request cents: Int) { choice.requestCents = cents }
    func limit(day cents: Int) { choice.dayCents = cents }

    /// The one that everything was written and tried with is taken without a question. A model that is not offered any more thinks no more.
    private func offer(_ found: [String], _ levels: [String: [ThinkingEffort]]) {
        (models, self.levels) = (found, levels)
        if let model = choice.model, found.contains(model) { return }
        choice.model = found.contains(Self.usual) ? Self.usual : found.count == 1 ? found.first : nil
    }

    static let usual = "claude-sonnet-5-6"

    private func keepChoice() {
        guard let data = try? JSONEncoder().encode(choice) else { return }
        defaults.set(data, forKey: Self.place)
    }
}

/// Where the keys lie, one for each provider.
struct KeyShelf {
    enum Found: Equatable {
        case found(Data), nothing
        /// Nobody has unlocked the phone since it started, or the Keychain refuses for another reason.
        case refused
    }

    let read: (Provider) -> Found
    let write: (Provider, Data) -> Bool
    let delete: (Provider) -> Bool

    /// On this phone only and in no backup. Requests come while it is locked, too.
    static var keychain: KeyShelf {
        func place(_ provider: Provider) -> [CFString: Any] {
            [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.mind", kSecAttrAccount: provider.rawValue]
        }
        return KeyShelf(
            read: { provider in
                var found: CFTypeRef?
                switch SecItemCopyMatching(place(provider).merging([kSecReturnData: true]) { $1 } as CFDictionary, &found) {
                case errSecSuccess: return (found as? Data).map { .found($0) } ?? .refused
                case errSecItemNotFound: return .nothing
                default: return .refused
                }
            },
            write: { provider, key in
                let updated = SecItemUpdate(place(provider) as CFDictionary, [kSecValueData: key] as CFDictionary)
                guard updated == errSecItemNotFound else { return updated == errSecSuccess }
                let item = place(provider).merging([kSecValueData: key, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 }
                return SecItemAdd(item as CFDictionary, nil) == errSecSuccess
            },
            delete: { provider in [errSecSuccess, errSecItemNotFound].contains(SecItemDelete(place(provider) as CFDictionary)) }
        )
    }
}
