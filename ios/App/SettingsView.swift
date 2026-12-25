import Looks
import SwiftUI

struct SettingsView: View {
    let assistant: Assistant
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colors) private var colors

    var body: some View {
        NavigationStack {
            Form { sections.listRowBackground(Rectangle().fill(.card)) }
                .scrollContentBackground(.hidden)
                .background { Rectangle().fill(.page).ignoresSafeArea() }
                .navigationTitle("Ayarlar")
                .toolbarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        // iOS fills this button with the tint and writes on it in white
                        Button { dismiss() } label: { Label { Text("Bitti") } icon: { Sign(.check) } }.tint(colors.deep)
                    }
                }
        }
        .presentationDetents([.large])
    }

    private var sections: some View {
        Group {
            Section {
                LabeledContent("Mac") {
                    Text(assistant.isMacThere ? "Bağlı" : "Bağlı değil").foregroundStyle(.soft)
                }
            } footer: {
                Footer("Freefall, Mac'indeki Claude ile düşünür. Mac'in açık olmalı ve telefonunla aynı Wi-Fi'ye ya da kabloya bağlı olmalı.")
            }
            Section {
                NavigationLink { AppearanceView() } label: {
                    LabeledContent {
                        Text(Look.named(look).name).foregroundStyle(.soft)
                    } label: {
                        Label { Text("Görünüm") } icon: { Sign(.palette).foregroundStyle(.signalText) }
                    }
                }
            } footer: {
                Footer("Renkler, düzen, hareket, yazı tipi ve boyutu, uygulama simgesi.")
            }
            Section {
                ForEach(Permission.allCases) { PermissionRow(permission: $0, hands: assistant.hands) }
            } header: {
                Header("Anında yaptıklarım")
            } footer: {
                Footer("İzin verirsen bunları ekranda gezinmeden, Mac'in kapalıyken bile hemen yaparım.")
            }
            Section {
                if assistant.plans.isEmpty {
                    Text("Henüz yok. Örneğin \"her sabah 8'de hava durumunu söyle\" de.").foregroundStyle(.soft)
                }
                ForEach(assistant.plans) { plan in
                    VStack(alignment: .leading, spacing: 3) {
                        Text(plan.task)
                        Text(plan.when).typeset(\.detail).foregroundStyle(.soft)
                    }
                }
                .onDelete { offsets in offsets.map { assistant.plans[$0] }.forEach(assistant.cancel) }
            } header: {
                Header("Planlananlar")
            }
            Section {
                Toggle("Sonucu sesli söyle", isOn: $isLoud).tint(colors.deep)
            }
            Section {
                Text("Ayarlar › Erişilebilirlik › Dokunma › Arkaya Dokun sayfasında Çift Dokunma için Freefall kestirmesini seç. İstersen bana \"arkaya dokunmayı ayarla\" de, ben yaparım.")
                    .foregroundStyle(.soft)
            } header: {
                Header("Arkaya iki kez vurunca açılsın")
            }
        }
    }
}

private struct Header: View {
    let text: LocalizedStringKey
    init(_ text: LocalizedStringKey) { self.text = text }
    var body: some View { Text(text).typeset(\.label).foregroundStyle(.soft) }
}

private struct Footer: View {
    let text: LocalizedStringKey
    init(_ text: LocalizedStringKey) { self.text = text }
    var body: some View { Text(text).typeset(\.detail).foregroundStyle(.soft) }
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
                Sign(.check).foregroundStyle(.signalText).accessibilityElement().accessibilityLabel("İzin verildi")
            } else {
                Button("İzin ver", action: allow)
            }
        } label: {
            Label { Text(permission.title) } icon: { Sign(permission.glyph).foregroundStyle(.soft) }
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
