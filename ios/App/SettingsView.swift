import SwiftUI

struct SettingsView: View {
    let assistant: Assistant
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Mac") {
                        Text(assistant.isMacThere ? "Bağlı" : assistant.isPaired ? "Bekleniyor" : "Tanışılmadı")
                    }
                } footer: {
                    Text("Freefall, Mac'indeki Claude ile düşünür. Mac'inde açık, telefonunla aynı Wi-Fi'de ya da kabloda olmalı.")
                }
                Section("Planlananlar") {
                    if assistant.plans.isEmpty {
                        Text("Henüz yok. Örneğin \"her sabah 8'de hava durumunu söyle\" de.").foregroundStyle(.secondary)
                    }
                    ForEach(assistant.plans) { plan in
                        VStack(alignment: .leading, spacing: 3) {
                            Text(plan.task)
                            Text(plan.when).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                    .onDelete { offsets in offsets.map { assistant.plans[$0] }.forEach(assistant.cancel) }
                }
                Section {
                    Toggle("Sonucu sesli söyle", isOn: $isLoud)
                }
                Section {
                    Text("Ayarlar, Erişilebilirlik, Dokunma, Arkaya Dokun sayfasında Çift Dokunma için Freefall kestirmesini seç. Yapmamı istersen \"arkaya dokunmayı ayarla\" de.")
                        .foregroundStyle(.secondary)
                } header: {
                    Text("Arkaya iki kez vurunca açılsın")
                }
            }
            .navigationTitle("Freefall")
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Bitti", systemImage: "checkmark") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}
