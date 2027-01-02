import Looks
import SwiftUI

/// Fills the sheet in which he chooses who thinks: on the phone with a key of his own, or on his Mac.
struct BrainChooser: View {
    private enum Place: Hashable { case key, provider(Provider), trust }

    let assistant: Assistant
    @State private var rail: BrainRail?
    @State private var search = ""
    @State private var path: [Place] = []
    @AppStorage("favouriteModels") private var favourites = Favourites(keys: [])

    /// The phone thinks by itself, or nobody else ever could.
    private var isHere: Bool { assistant.alone.isOn || assistant.here.isAlone() }

    var body: some View {
        NavigationStack(path: $path) {
            // full trust ends by the clock
            TimelineView(.everyMinute) { timeline in BrainSheet(state: state(at: timeline.date), actions: actions) }
                .toolbarVisibility(.hidden, for: .navigationBar)
                .navigationDestination(for: Place.self) { place in
                    switch place {
                    case .key: OwnKeyPage(mind: assistant.mind)
                    case let .provider(provider): ProviderPage(provider: provider, brains: assistant.brains)
                    case .trust: TrustPage(assistant: assistant)
                    }
                }
        }
        .presentationDetents([.fraction(0.75), .large])
        // what there is to choose each of them tells anew, also once the Mac has come and said whom there is
        .task(id: [assistant.isMacThere, assistant.brains.rows.isEmpty]) {
            if isHere { return await assistant.mind.lookAround() }
            for row in assistant.brains.rows where access(row) == .ready { assistant.brains.list(row.provider) }
        }
    }

    private func state(at now: Date) -> BrainSheetState {
        let trust = assistant.trust.current(at: now), selected = selected
        return BrainSheetState(
            providers: isHere ? ownProviders : macProviders, selected: selected, favorites: favourites.keys,
            // nobody has favourites at first, and then he sees who is in use
            rail: rail ?? (favourites.keys.isEmpty ? selected.map { .provider($0.providerID) } : nil) ?? .favorites,
            search: search, effort: isHere ? assistant.mind.choice.effort : assistant.brains.used?.effort.flatMap(ThinkingEffort.init), hasAutomaticEffort: isHere,
            hold: isHere || assistant.isMacThere ? nil : localized("Mac'ine bağlı değilim. Bağlanınca seçebilirsin."), trust: trust.mode, fullTrustEnd: trust.mode == .full ? trust.end : nil, alone: alone
        )
    }

    private var selected: BrainModelKey? {
        if isHere { return assistant.mind.choice.model.map { BrainModelKey(providerID: assistant.mind.choice.provider.rawValue, modelID: $0) } }
        return assistant.brains.used.map { BrainModelKey(providerID: $0.provider.rawValue, modelID: $0.model) }
    }

    private var ownProviders: [BrainProvider] {
        OwnMind.houses.map { provider in
            let models = assistant.mind.offered[provider] ?? []
            return BrainProvider(id: provider.rawValue, name: provider.title, access: assistant.mind.keyed.contains(provider) ? .ready : .needsKey, models: models.map { model in
                BrainChoice(id: model, providerID: provider.rawValue, name: Brains.name(of: model), note: nil, isRecommended: model == OwnMind.usual, efforts: assistant.mind.efforts(of: model, by: provider))
            })
        }
    }

    private var macProviders: [BrainProvider] {
        assistant.brains.rows.map { row in
            BrainProvider(id: row.provider.rawValue, name: row.provider.title, tag: row.provider == .claudeKey ? "API" : nil, access: access(row), models: row.models.map { model in
                let trial = row.trial.flatMap { $0.choice.model == model ? $0 : nil }
                return BrainChoice(
                    id: model, providerID: row.provider.rawValue, name: Brains.name(of: model), note: trial.map { localized("\($0.of) işten \($0.right) doğru") }, isRecommended: model == OwnMind.usual, efforts: row.levels(of: model)
                )
            }, note: row.trouble ?? (row.isBusy ? localized("Modeller geliyor.") : nil))
        }
    }

    private func access(_ row: Brains.Row) -> BrainProvider.Access { row.provider.needsKey && !row.hasKey ? .needsKey : .ready }

    private var alone: BrainAlone {
        switch assistant.shownAlone {
        case .off: .switchable(.off)
        case .on: .switchable(.on)
        case let .incomplete(why), let .beginning(why), let .kept(why), let .impossible(why): .locked(why)
        }
    }

    private var actions: BrainSheetActions {
        BrainSheetActions(
            selectRail: { rail = $0 },
            selectModel: choose,
            toggleFavorite: { favourites = favourites.toggling($0) },
            setEffort: { effort in if isHere { assistant.mind.choose(effort: effort) } else if let effort { assistant.brains.think(effort) } },
            // full trust takes his face, and how long it lasts is chosen with it
            setTrust: { mode in if mode == .full { path = [.trust] } else { assistant.trust = assistant.trust.with(mode, until: nil) } },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            setAlone: { $0 == .on ? assistant.leaveMac() : assistant.takeMacBack() },
            openKeySetup: { id in
                guard let provider = Provider(rawValue: id) else { return }
                if isHere { assistant.mind.choose(provider) }
                path = [isHere ? .key : .provider(provider)]
            },
            search: { search = $0 }
        )
    }

    private func choose(_ key: BrainModelKey) {
        guard let provider = Provider(rawValue: key.providerID) else { return }
        if isHere { assistant.mind.choose(key.modelID, of: provider) } else { assistant.brains.use(key.modelID, of: provider) }
    }
}

/// The models he has marked with a star, as they are stored.
struct Favourites: RawRepresentable, Equatable {
    let keys: Set<BrainModelKey>

    init(keys: Set<BrainModelKey>) { self.keys = keys }

    init?(rawValue: String) {
        guard let keys = try? JSONDecoder().decode(Set<BrainModelKey>.self, from: Data(rawValue.utf8)) else { return nil }
        self.keys = keys
    }

    var rawValue: String { (try? JSONEncoder().encode(keys)).map { String(decoding: $0, as: UTF8.self) } ?? "[]" }

    func toggling(_ key: BrainModelKey) -> Favourites { Favourites(keys: keys.symmetricDifference([key])) }
}
