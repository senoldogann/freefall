import SwiftUI

struct SettingsView: View {
    let assistant: Assistant
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @AppStorage(Voice.key) private var voice = Voice.chosen
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Mac") {
                        Text(assistant.isMacThere ? "Bağlı" : "Bağlı değil")
                    }
                } footer: {
                    Text("Freefall, Mac'indeki Claude ile düşünür. Mac'in açık olmalı ve telefonunla aynı Wi-Fi'ye ya da kabloya bağlı olmalı.")
                }
                Section {
                    ForEach(Permission.allCases) { PermissionRow(permission: $0, hands: assistant.hands) }
                } header: {
                    Text("Anında yaptıklarım")
                } footer: {
                    Text("İzin verirsen bunları ekranda gezinmeden, Mac'in kapalıyken bile hemen yaparım.")
                }
                Section {
                    NavigationLink { TrustPage(assistant: assistant) } label: { LabeledContent("Ne kadar sorayım?", value: assistant.trust.current(at: .now).mode.name) }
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
                    NavigationLink("Hafıza") { MemoryView(memory: assistant.memory, isMacThere: assistant.isMacThere) }
                } footer: {
                    Text("Hakkında ne biliyorsam burada. Düzeltebilir ve silebilirsin.")
                }
                Section {
                    Toggle("Sonucu sesli söyle", isOn: $isLoud)
                    if isLoud {
                        NavigationLink { VoicePage(assistant: assistant) } label: { LabeledContent("Ses", value: voice.name) }
                    }
                }
                Section {
                    Text("Ayarlar › Erişilebilirlik › Dokunma › Arkaya Dokun sayfasında Çift Dokunma için Freefall kestirmesini seç. İstersen bana \"arkaya dokunmayı ayarla\" de, ben yaparım.")
                        .foregroundStyle(.secondary)
                } header: {
                    Text("Arkaya iki kez vurunca açılsın")
                }
            }
            .navigationTitle("Ayarlar")
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Bitti", systemImage: "checkmark") { dismiss() }
                }
            }
        }
        .presentationDetents([.large])
    }
}

private struct PermissionRow: View {
    let permission: Permission
    let hands: Hands
    @State private var isGiven = false
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        LabeledContent {
            if isGiven {
                Image(systemName: "checkmark").foregroundStyle(Color(.signalText)).accessibilityLabel("İzin verildi")
            } else {
                Button("İzin ver", action: allow)
            }
        } label: {
            Label { Text(permission.title) } icon: { Image(systemName: permission.symbol).foregroundStyle(.secondary) }
        }
        .onChange(of: scenePhase, initial: true) { isGiven = permission.isGiven }
    }

    private func allow() {
        // iOS asks only once; after a no the switch is in Settings
        guard permission.canBeAsked else {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
            return
        }
        Task {
            await hands.ask(for: permission)
            isGiven = permission.isGiven
        }
    }
}
