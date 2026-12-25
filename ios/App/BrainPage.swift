import Looks
import SwiftUI

/// Whom the owner lets think: his Claude plan, or somebody else whose key he gives.
struct BrainPage: View {
    let brains: Brains
    let isMacThere: Bool

    var body: some View {
        Page {
            if !isMacThere {
                Section {
                    Label { Text("Beyin Mac'inden çalışır. Ona bağlanınca değiştirebilirsin.") } icon: { Sign(.warning) }.foregroundStyle(.soft)
                }
            }
            Section { row(.claudePlan) } header: { Header("Aboneliğin") }
            Section { ForEach([Provider.claudeKey, .openAI, .gemini, .openRouter, .xai], content: row) } header: { Header("Kendi anahtarınla") }
            Section { row(.ollama) } header: {
                Header("Mac'inde")
            } footer: {
                Footer("Seçtiğin beyin cevap vermezse kendiliğimden başkasına geçmem, sana söylerim.")
            }
        }
        .disabled(!isMacThere)
        .navigationTitle("Beyin")
    }

    private func row(_ provider: Provider) -> some View {
        let isUsed = brains.used?.provider == provider
        return NavigationLink { ProviderPage(provider: provider, brains: brains) } label: {
            LabeledContent {
                Sign(.check).foregroundStyle(.signalText).opacity(isUsed ? 1 : 0)
            } label: {
                Text(provider.name)
                Text(isUsed ? brains.used.map { Brains.name(of: $0.model) } ?? "" : state(of: provider)).typeset(\.detail).foregroundStyle(.soft)
            }
        }
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }

    private func state(of provider: Provider) -> String {
        guard provider.needsKey else { return provider == .ollama ? "Mac'indeki modeller" : "Ek ücret yok" }
        return brains.row(of: provider)?.hasKey == true ? "Anahtarı var" : "Anahtar istiyor"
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
    @Environment(\.openURL) private var openURL

    var body: some View {
        let row = brains.row(of: provider)
        Page {
            if provider.needsKey { keySection(row) }
            if !provider.needsKey || row?.hasKey == true {
                modelSection(row)
                trialSection(row)
            }
            if let trouble = row?.trouble {
                Section { Label { Text(trouble) } icon: { Sign(.warning) }.foregroundStyle(.signalText) }
            }
        }
        .navigationTitle(provider.name)
        .task { brains.list(provider) }
        .animation(.default, value: row)
    }

    private func keySection(_ row: Brains.Row?) -> some View {
        Section {
            if row?.hasKey == true {
                LabeledContent("Anahtar") { Text("…\(row?.keyEnd ?? "")").foregroundStyle(.soft) }
                PageButton("Anahtarı sil", role: .destructive) { brains.dropKey(of: provider) }
            } else {
                SecureField("API anahtarı", text: $key).textInputAutocapitalization(.never).autocorrectionDisabled()
                PageButton("Kontrol et ve kaydet") {
                    brains.keep(key, for: provider)
                    key = ""
                }
                .disabled(key.isEmpty || row?.isBusy == true)
                if let keys = provider.keys { PageButton("Anahtar al") { openURL(keys) } }
            }
        } footer: {
            Footer("Anahtarın telefonda kalmaz, Mac'inin Anahtar Zinciri'nde durur.")
        }
    }

    @ViewBuilder
    private func modelSection(_ row: Brains.Row?) -> some View {
        let models = row?.models ?? []
        Section {
            if models.isEmpty {
                Text(row?.isBusy == true ? "Modellerini soruyorum" : "Hiç modeli yok").foregroundStyle(.soft)
            } else {
                NavigationLink { ModelPage(models: models, picked: $picked, chosen: model(row)) } label: {
                    LabeledContent("Model") { Text(model(row).map(Brains.name) ?? "Seç").foregroundStyle(.soft) }
                }
            }
        } footer: {
            VStack(alignment: .leading, spacing: 8) {
                switch provider {
                case .claudePlan: Footer("Söylediklerin ve ekranındaki yazılar Claude'a gider. Parola, kart ve kodları göndermem.")
                case .ollama: Footer("Mac'indeki modellerle hiçbir şey dışarı çıkmaz. Adı \":cloud\" ile bitenler Ollama'nın sunucularında çalışır, kullandıkça ödersin.")
                default: Footer("Söylediklerin ve ekranındaki yazılar \(provider.name) sunucularına gider. Parola, kart ve kodları göndermem. Kullandıkça \(provider.name) hesabından ödersin; hızlı olmak için cümlen bitmeden de sorarım.")
                }
                if provider != .claudePlan, provider != .claudeKey { Footer("Bu beyinle geri alınamayan her adımda sana sorarım.") }
            }
        }
    }

    @ViewBuilder
    private func trialSection(_ row: Brains.Row?) -> some View {
        if let model = model(row) {
            let trial = row?.trial.flatMap { $0.choice.model == model ? $0 : nil }
            let isUsed = brains.used == Brains.Choice(provider: provider, model: model)
            Section {
                if let trial {
                    LabeledContent("\(trial.of) işten \(trial.right) doğru") {
                        Text("\((Double(trial.ms) / 1000).formatted(.number.precision(.fractionLength(1)))) sn").foregroundStyle(.soft)
                    }
                }
                Button { brains.examine(model, of: provider) } label: {
                    HStack {
                        Text(row?.isBusy == true ? "Deniyorum" : trial == nil ? "Dene" : "Yeniden dene").foregroundStyle(.signalText)
                        Spacer()
                        if row?.isBusy == true { ProgressView() }
                    }
                }
                .disabled(row?.isBusy == true)
                if isUsed {
                    LabeledContent("Kullanılıyor") { Sign(.check).foregroundStyle(.signalText) }
                } else if let trial {
                    PageButton("Bunu kullan") { if trial.right < trial.of { isAskingAnyway = true } else { brains.use(model, of: provider) } }
                        .confirmationDialog("Yanlış yere dokunabilir", isPresented: $isAskingAnyway, titleVisibility: .visible) {
                            Button("Yine de kullan") { brains.use(model, of: provider) }
                        } message: {
                            Text("\(trial.of) küçük işin \(trial.of - trial.right) tanesini yanlış yaptı.")
                        }
                }
            } header: {
                Header("Sınav")
            } footer: {
                Footer("Uydurma ekranlarla yedi küçük iş yaptırırım, telefonunda hiçbir şeye dokunmaz. Süre, ilk adıma kadar geçen zaman.")
            }
        }
    }

    /// The one picked here, else the one in use or examined last, else the only one there is.
    private func model(_ row: Brains.Row?) -> String? {
        picked ?? (brains.used?.provider == provider ? brains.used?.model : nil) ?? row?.trial?.choice.model ?? (row?.models.count == 1 || provider == .claudeKey ? row?.models.first : nil)
    }
}

/// All models of one provider. Some have hundreds.
private struct ModelPage: View {
    let models: [String]
    @Binding var picked: String?
    let chosen: String?
    @State private var words = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Page {
            Section {
                ForEach(models.filter { words.isEmpty || $0.localizedCaseInsensitiveContains(words) }, id: \.self) { model in
                    Button {
                        picked = model
                        dismiss()
                    } label: {
                        LabeledContent { Sign(.check).foregroundStyle(.signalText).opacity(model == chosen ? 1 : 0) } label: { Text(Brains.name(of: model)) }.contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(model == chosen ? .isSelected : [])
                }
            }
        }
        .navigationTitle("Model")
        .searchable(text: $words, prompt: "Ara")
    }
}
