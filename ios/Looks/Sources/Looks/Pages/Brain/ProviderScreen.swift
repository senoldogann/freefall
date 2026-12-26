import SwiftUI

/// One that can think: its key, its model, and an examination before it may do anything. The large button is always the next step.
public struct ProviderScreen: View {
    private let state: ProviderState
    /// The key while it is typed.
    @Binding private var key: String
    private let actions: ProviderActions

    public init(state: ProviderState, key: Binding<String>, actions: ProviderActions) {
        self.state = state
        _key = key
        self.actions = actions
    }

    public var body: some View {
        PageScreen(state.offer.name) {
            if !state.isMacThere { MacIsAway() }
            if let used = state.used {
                PageGroup { HeroRow(.check, title: "Şu an kullanılan", detail: used.name, tone: .calm) }
            }
            if let trouble = state.trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            Group {
                if state.key == .missing { keyToGive } else { examination }
                next
            }
            .disabled(!state.isMacThere)
            PageGroup("Bilmen gerekenler") { ForEach(state.facts) { StatusLine($0.glyph, $0.text, tone: .calm) } }
            if case .kept(let end) = state.key {
                PageGroup("Anahtar", note: Self.keyPlace) {
                    ValueRow(RowLabel("API anahtarı").sign(.key).value("…\(end)"))
                    DangerRow("Anahtarı sil", action: actions.dropKey)
                }
                    .disabled(!state.isMacThere)
            }
        }
    }

    private static let keyPlace = "Telefonda kalmaz, Mac'inin Anahtar Zinciri'nde durur."

    private var keyToGive: some View {
        PageGroup("Anahtar", note: Self.keyPlace) {
            if state.isBusy {
                WaitingRow("Anahtarı kontrol ediyorum")
            } else {
                SecretRow("API anahtarı", text: $key)
                ButtonRow("Anahtar al", action: actions.getKey)
            }
        }
    }

    private var examination: some View {
        PageGroup("Model ve sınav", note: state.model == nil ? nil : "Sınavda yedi küçük iş yaptırırım. Ekranlar uydurmadır, telefonunda hiçbir şeye dokunmam.") {
            if state.models.isEmpty {
                if state.isBusy { WaitingRow("Modellerini soruyorum") } else { ValueRow("Hiç modeli yok") }
            } else {
                LinkRow(RowLabel("Model").value(state.model?.name ?? "Seç").detail(state.model.flatMap(state.offer.warning)), to: ModelsPlace())
            }
            if state.model != nil {
                if let trial = state.trial { ValueRow(trial.label) }
                if state.isBusy, !state.models.isEmpty { WaitingRow("Sınav sürüyor") }
                if state.trial != nil, !state.isBusy { ButtonRow("Yeniden sına", action: actions.examine) }
            }
        }
    }

    @ViewBuilder
    private var next: some View {
        switch state.step {
        case .giveKey: MainButton("Kontrol et ve kaydet", action: actions.keepKey).disabled(key.isEmpty)
        case .examine: MainButton("Sınavı başlat", action: actions.examine)
        case .use: MainButton("Bunu kullan", action: actions.use)
        case .wait, .nothing: EmptyView()
        }
    }
}

/// All models of one that can think. Some have hundreds, so the app adds a field to search in them.
public struct ModelsScreen: View {
    private let offer: BrainOffer
    private let models: [BrainModel]
    private let chosen: BrainModel.ID?
    private let words: String
    private let choose: (BrainModel) -> Void

    public init(offer: BrainOffer, models: [BrainModel], chosen: BrainModel.ID?, words: String, choose: @escaping (BrainModel) -> Void) {
        self.offer = offer
        self.models = models
        self.chosen = chosen
        self.words = words
        self.choose = choose
    }

    public var body: some View {
        let found = Self.models(models, with: words)
        PageScreen("Model") {
            if found.isEmpty {
                PageNote(words.isEmpty ? "Hiç modeli yok." : "“\(words)” diye bir model yok.")
            } else {
                LongGroup(nil, found) { model in
                    ChoiceRow(RowLabel(model.name).detail(offer.warning(about: model)), isChosen: model.id == chosen) { choose(model) }
                }
            }
        }
    }

    static func models(_ all: [BrainModel], with words: String) -> [BrainModel] {
        words.isEmpty ? all : all.filter { $0.name.localizedCaseInsensitiveContains(words) || $0.id.localizedCaseInsensitiveContains(words) }
    }
}
