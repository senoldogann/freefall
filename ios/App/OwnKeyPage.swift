import Looks
import SwiftUI

/// Fills the page "Kendi anahtarın" of the package.
struct OwnKeyPage: View {
    let mind: OwnMind
    @State private var key = ""
    @State private var isAskingToDrop = false
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var isReduced

    var body: some View {
        OwnKeyScreen(state: OwnKeyState(mind), key: $key, actions: actions)
            .navigationDestination(for: ModelsPlace.self) { _ in
                ModelPage(offer: mind.choice.provider.offer, models: mind.models, picked: Binding { nil } set: { if let model = $0 { mind.choose(model: model) } }, chosen: mind.choice.model)
            }
            .alert(localized("Anahtar silinsin mi?"), isPresented: $isAskingToDrop) {
                Button(localized("Sil"), role: .destructive) { mind.dropKey() }
                Button(localized("Vazgeç"), role: .cancel) {}
            } message: {
                Text(localized("Bu telefondan silinir. \(mind.choice.provider.house.company) hesabında durmaya devam eder, oradan da kapatabilirsin."))
            }
            .task(id: mind.choice.provider) { await mind.lookAgain() }
            .animation(isReduced ? nil : .default, value: OwnKeyState(mind))
    }

    private var actions: OwnKeyActions {
        OwnKeyActions(
            keepKey: {
                let typed = key
                key = ""
                Task { await mind.keep(typed: typed) }
            },
            dropKey: { isAskingToDrop = true },
            choose: { house in
                guard let provider = Provider(rawValue: house.id) else { return }
                // what was typed for one must not go to another
                key = ""
                mind.choose(provider)
            },
            setEffort: { mind.choose(effort: $0) },
            openConsole: { if let keys = mind.choice.provider.keys { openURL(keys) } },
            setRequestLimit: { mind.limit(request: $0) },
            setDayLimit: { mind.limit(day: $0) }
        )
    }
}

extension OwnKeyState {
    @MainActor
    init(_ mind: OwnMind) {
        self.init(
            houses: OwnMind.houses.map(\.house), house: mind.choice.provider.house, model: mind.choice.model.map(BrainModel.init), efforts: mind.efforts, effort: mind.choice.effort, hasKey: mind.hasKey, isBusy: mind.isBusy,
            trouble: mind.shownTrouble, usedToday: mind.spentToday, requestLimit: mind.choice.requestCents, dayLimit: mind.choice.dayCents
        )
    }
}

extension Provider {
    var house: KeyHouse {
        let (company, toCompany, console) = switch self {
        case .claudePlan, .claudeKey: ("Anthropic", localized("Anthropic'e"), "Claude Console")
        case .openAI: ("OpenAI", localized("OpenAI'ye"), "OpenAI Platform")
        case .gemini: ("Google", localized("Google'a"), "Google AI Studio")
        case .openRouter: ("OpenRouter", localized("OpenRouter'a"), "OpenRouter")
        case .xai: ("xAI", localized("xAI'ye"), "xAI Console")
        case .ollama: ("Ollama", localized("Ollama'ya"), "Ollama")
        }
        return KeyHouse(id: rawValue, name: name, company: company, toCompany: toCompany, console: console, isClaude: self == .claudeKey)
    }
}
