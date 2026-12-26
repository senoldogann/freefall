import AlarmKit
import Looks
import SwiftUI

struct SettingsView: View {
    let assistant: Assistant
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @AppStorage(Voice.key) private var voice = Voice.chosen
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @State private var isReachedAnywhere = PrivateNetwork.address != nil
    @State private var alarms: [SetAlarm] = []
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colors) private var colors

    var body: some View {
        NavigationStack {
            Page {
                Section {
                    LabeledContent("Mac") {
                        Text(assistant.isMacThere ? "Bağlı" : "Bağlı değil").foregroundStyle(.soft)
                    }
                    NavigationLink { BrainPage(brains: assistant.brains, isMacThere: assistant.isMacThere) } label: {
                        LabeledContent("Beyin") { Text(assistant.brains.used?.provider.name ?? "").foregroundStyle(.soft) }
                    }
                } footer: {
                    Footer(isReachedAnywhere ? "Mac'inin açık olması yeter. Dışarıdayken ona Tailscale üzerinden ulaşırım." : "Mac'inin açık ve telefonunla aynı Wi-Fi'de olması yeter. Dışarıda da çalışsın istersen ikisine de Tailscale kur.")
                }
                Section {
                    NavigationLink { OutsidePage(ownWay: assistant.ownWay) } label: {
                        LabeledContent("Dışarıda") { Text(assistant.ownWay.isOn ? "Açık" : "Kapalı").foregroundStyle(.soft) }
                    }
                } footer: {
                    Footer("Wi-Fi yokken de ekranı okuyup dokunabileyim.")
                }
                Section {
                    NavigationLink { AppearanceView() } label: {
                        LabeledContent("Görünüm") { Text(Look.named(look).name).foregroundStyle(.soft) }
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
                    NavigationLink { TrustPage(assistant: assistant) } label: {
                        LabeledContent("Ne kadar sorayım?") { Text(assistant.trust.current(at: .now).mode.name).foregroundStyle(.soft) }
                    }
                }
                if !alarms.isEmpty {
                    Section {
                        ForEach(alarms) { one in
                            VStack(alignment: .leading, spacing: 3) {
                                Text(assistant.hands.when(one.alarm).capitalizedFirst)
                                if !one.alarm.label.isEmpty { Text(one.alarm.label).typeset(\.detail).foregroundStyle(.soft) }
                            }
                        }
                        .onDelete { offsets in
                            for one in offsets.map({ alarms[$0] }) { try? assistant.hands.silence(one) }
                            findAlarms()
                        }
                    } header: {
                        Header("Alarmlar")
                    } footer: {
                        Footer("Bunları ben kurdum, Saat uygulaması göstermez. \"14.00 alarmını sil\" demen de yeter.")
                    }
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
                    NavigationLink("Hafıza") { MemoryView(memory: assistant.memory, isMacThere: assistant.isMacThere) }
                } footer: {
                    Footer("Hakkında ne biliyorsam burada. Düzeltebilir ve silebilirsin.")
                }
                Section {
                    Toggle("Sonucu sesli söyle", isOn: $isLoud).tint(colors.deep)
                    if isLoud {
                        NavigationLink { VoicePage(assistant: assistant) } label: {
                            LabeledContent("Ses") { Text(voice.name).foregroundStyle(.soft) }
                        }
                    }
                }
                Section {
                    NavigationLink("Düğmelerle başlat") { ButtonsPage() }
                } footer: {
                    Footer("Telefonun bir düğmesine bas, dinleyeyim. Bir daha basarsan cümlen orada biter.")
                }
            }
            .navigationTitle("Ayarlar")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    // iOS fills this button with the tint and writes on it in white
                    Button { dismiss() } label: { Label { Text("Bitti") } icon: { Sign(.check) } }.tint(colors.deep)
                }
            }
        }
        .presentationDetents([.large])
        .task {
            findAlarms()
            for await _ in AlarmManager.shared.alarmUpdates { findAlarms() }
        }
    }
}

extension SettingsView {
    private func findAlarms() { alarms = (try? assistant.hands.alarms()) ?? [] }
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
                PageButton("İzin ver", action: allow)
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
