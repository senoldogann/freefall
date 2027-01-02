import Looks
import SwiftUI

/// Fills the page "Beyin" of the package: whom the owner lets think, his Claude plan or somebody else whose key he gives.
struct BrainPage: View {
    let brains: Brains
    let isMacThere: Bool

    var body: some View {
        BrainScreen(state: BrainState(isMacThere: isMacThere, used: used, rows: Provider.allCases.map(row)))
            .navigationDestination(for: BrainPlace.self) { place in
                if let provider = Provider(rawValue: place.id) { ProviderPage(provider: provider, brains: brains) }
            }
    }

    private var used: BrainState.Used? {
        brains.used.map { used in
            let trial = brains.row(of: used.provider)?.trial.flatMap { $0.choice.isSameModel(as: used) ? $0 : nil }
            return BrainState.Used(offer: used.provider.offer, model: BrainModel(used.model), trial: trial.map(BrainTrial.init))
        }
    }

    private func row(_ provider: Provider) -> BrainState.Row {
        BrainState.Row(offer: provider.offer, standing: brains.row(of: provider).map(standing) ?? .nothing)
    }

    private func standing(_ row: Brains.Row) -> BrainState.Row.Standing {
        if row.isBusy { return .busy }
        if row.trouble != nil { return .trouble }
        // without its key an old examination is of no use
        if row.provider.needsKey, !row.hasKey { return .nothing }
        if let trial = row.trial { return .examined(BrainTrial(trial)) }
        return row.hasKey ? .hasKey : .nothing
    }
}

/// One of them: its key, its models, and an examination before it may do anything.
struct ProviderPage: View {
    let provider: Provider
    let brains: Brains
    @State private var key = ""
    /// Picked on this page and not used yet.
    @State private var picked: String?
    @State private var isAskingAnyway = false
    @State private var isAskingToDrop = false
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var isReduced

    var body: some View {
        let row = brains.row(of: provider)
        let model = model(row)
        let trial = row?.trial.flatMap { $0.choice.model == model ? $0 : nil }
        ProviderScreen(state: state(row, model, trial), key: $key, actions: actions(model, trial))
            .navigationDestination(for: ModelsPlace.self) { _ in
                ModelPage(offer: provider.offer, models: row?.models ?? [], picked: $picked, chosen: model)
            }
            .alert(localized("Yanlış yere dokunabilir"), isPresented: $isAskingAnyway, presenting: trial) { trial in
                Button(localized("Yine de kullan")) { brains.use(trial.choice.model, of: provider) }
                Button(localized("Vazgeç"), role: .cancel) {}
            } message: { trial in
                Text(localized("\(trial.of) küçük işin \(trial.of - trial.right) tanesini yanlış yaptı."))
            }
            .alert(localized("Anahtar silinsin mi?"), isPresented: $isAskingToDrop) {
                Button(localized("Sil"), role: .destructive) { brains.dropKey(of: provider) }
                Button(localized("Vazgeç"), role: .cancel) {}
            } message: {
                if brains.used?.provider == provider { Text(localized("Bundan sonra yine aboneliğindeki Claude düşünür.")) }
            }
            .task { brains.list(provider) }
            .animation(isReduced ? nil : .default, value: row)
    }

    private func state(_ row: Brains.Row?, _ model: String?, _ trial: Brains.Trial?) -> ProviderState {
        ProviderState(
            offer: provider.offer,
            key: !provider.needsKey ? .notNeeded : row?.hasKey == true ? .kept(end: row?.keyEnd ?? "") : .missing,
            isBusy: row?.isBusy == true,
            models: (row?.models ?? []).map(BrainModel.init),
            model: model.map(BrainModel.init),
            trial: trial.map(BrainTrial.init),
            used: brains.used.flatMap { $0.provider == provider ? BrainModel($0.model) : nil },
            trouble: row?.trouble,
            isMacThere: Assistant.shared.isMacThere
        )
    }

    private func actions(_ model: String?, _ trial: Brains.Trial?) -> ProviderActions {
        ProviderActions(
            keepKey: {
                brains.keep(key, for: provider)
                key = ""
            },
            dropKey: { isAskingToDrop = true },
            getKey: { if let keys = provider.keys { openURL(keys) } },
            examine: { if let model { brains.examine(model, of: provider) } },
            use: {
                guard let trial else { return }
                if trial.right < trial.of { isAskingAnyway = true } else { brains.use(trial.choice.model, of: provider) }
            }
        )
    }

    /// The one picked here, else the one in use or examined last, else the only one there is.
    private func model(_ row: Brains.Row?) -> String? {
        picked ?? (brains.used?.provider == provider ? brains.used?.model : nil) ?? row?.trial?.choice.model ?? (row?.models.count == 1 || provider == .claudeKey ? row?.models.first : nil)
    }
}

/// All models of one provider. Some have hundreds.
struct ModelPage: View {
    let offer: BrainOffer
    let models: [String]
    @Binding var picked: String?
    let chosen: String?
    @State private var words = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ModelsScreen(offer: offer, models: models.map(BrainModel.init), chosen: chosen, words: words) { model in
            picked = model.id
            dismiss()
        }
        .searchable(text: $words, prompt: localized("Ara"))
    }
}

extension Provider {
    var offer: BrainOffer {
        BrainOffer(id: rawValue, name: name, toWhom: toWhom, terms: self == .claudePlan ? .plan : self == .ollama ? .onMac : .key, isClaude: self == .claudePlan || self == .claudeKey)
    }

    var toWhom: String {
        switch self {
        case .claudePlan, .claudeKey: localized("Claude'a")
        case .openAI: localized("OpenAI'ye")
        case .gemini: localized("Gemini'ye")
        case .openRouter: localized("OpenRouter'a")
        case .xai: localized("xAI'ye")
        case .ollama: localized("Ollama'ya")
        }
    }
}

extension BrainModel {
    @MainActor init(_ id: String) { self.init(id: id, name: Brains.name(of: id)) }
}

private extension BrainTrial {
    @MainActor init(_ trial: Brains.Trial) { self.init(right: trial.right, of: trial.of, seconds: Double(trial.ms) / 1000) }
}
