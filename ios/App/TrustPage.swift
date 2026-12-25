import LocalAuthentication
import SwiftUI

/// How much Freefall may do without asking. Full trust needs the owner's face, and it ends by itself unless he says
/// otherwise.
struct TrustPage: View {
    let assistant: Assistant
    @State private var span = Trust.Span.halfHour
    @State private var problem: String?

    var body: some View {
        TimelineView(.everyMinute) { timeline in
            let trust = assistant.trust.current(at: timeline.date)
            Form {
                Section {
                    ForEach(Trust.Mode.allCases) { mode in row(mode, isChosen: mode == trust.mode) }
                } footer: {
                    Text("Ödeme, yeni hesap ve telefonun bağlantısını kesecek adımlar için her zaman sorarım. Şifreni ve güvenlik ayarlarını yalnızca sen değiştirirsin.")
                }
                Section {
                    if trust.mode == .full {
                        LabeledContent("Biter", value: trust.end)
                        Button("Şimdi bitir") { assistant.trust = assistant.trust.with(.smart, until: nil) }
                    } else {
                        Picker("Süre", selection: $span) {
                            ForEach(Trust.Span.allCases) { Text($0.name).tag($0) }
                        }
                    }
                } header: {
                    Text("Tam yetki")
                } footer: {
                    Text("Açmak için Face ID gerekir. Süre dolunca kendiliğinden Akıllı'ya dönerim. Planlanmış işlerde tam yetkiyi hiç kullanmam.")
                }
                Section {
                    Toggle("Sesli istekte kilidi aç", isOn: Binding { trust.opensWhenAsked == true } set: { letOpen($0) })
                } header: {
                    Text("Kilitli telefon")
                } footer: {
                    Text("Kapalıyken kilitli telefonda yalnızca alarm, sayaç, hatırlatma, saat ve hava işlerini yaparım. Açarsan telefonunu eline alan herkes konuşarak iş yaptırabilir. Planladığın işler için kilidi zaten ben açarım.")
                }
            }
        }
        .navigationTitle("Ne kadar sorayım?")
        .toolbarTitleDisplayMode(.inline)
        .alert("Bu izin verilmedi", isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button("Tamam") { problem = nil }
        } message: { Text($0) }
    }

    private func row(_ mode: Trust.Mode, isChosen: Bool) -> some View {
        Button { choose(mode) } label: {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(mode.name)
                    Text(mode.promise).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                Image(systemName: "checkmark").foregroundStyle(Color(.signalText)).opacity(isChosen ? 1 : 0)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private func choose(_ mode: Trust.Mode) {
        guard mode == .full else { return assistant.trust = assistant.trust.with(mode, until: nil) }
        Task {
            guard await isOwner(why: "Sormadan iş yapmama izin vermek için") else { return }
            assistant.trust = assistant.trust.with(.full, until: span.end(from: .now, in: .current))
        }
    }

    private func letOpen(_ mayOpen: Bool) {
        Task {
            if mayOpen { guard await isOwner(why: "Kilitli telefonu açmama izin vermek için") else { return } }
            assistant.trust.opensWhenAsked = mayOpen
        }
    }

    /// The passcode is not enough, because the Mac knows it.
    private func isOwner(why: String) async -> Bool {
        let face = LAContext()
        face.localizedFallbackTitle = ""
        do {
            return try await face.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: why)
        } catch LAError.userCancel, LAError.appCancel, LAError.systemCancel {
            return false
        } catch {
            problem = "Seni Face ID ile tanıyamadım."
            return false
        }
    }
}

/// Reminds the owner on the first page that nothing is asked at the moment. A touch ends it.
struct FullTrustChip: View {
    let assistant: Assistant

    var body: some View {
        TimelineView(.everyMinute) { timeline in
            let trust = assistant.trust.current(at: timeline.date)
            if trust.mode == .full {
                Button { assistant.trust = assistant.trust.with(.smart, until: nil) } label: {
                    Label { Text("Tam yetki · \(trust.end)") } icon: { Image(systemName: "lock.open.fill") }
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(Color(.signalText))
                        .padding(.horizontal, 14)
                        .frame(minHeight: 44)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 14))
                .accessibilityHint("Bitirir")
            }
        }
    }
}

extension Trust {
    /// How long full trust lasts.
    enum Span: CaseIterable, Identifiable {
        case halfHour, today, open

        var id: Self { self }

        var name: String {
            switch self {
            case .halfHour: "30 dakika"
            case .today: "Bugün bitene kadar"
            case .open: "Ben bitirene kadar"
            }
        }

        func end(from date: Date, in calendar: Calendar) -> Date? {
            switch self {
            case .halfHour: date.addingTimeInterval(30 * 60)
            case .today: calendar.dateInterval(of: .day, for: date)?.end
            case .open: nil
            }
        }
    }

    /// "14:30'a kadar" without the case ending, which would have to follow the sound of the number.
    var end: String { until.map { "bitiş \($0.formatted(date: .omitted, time: .shortened))" } ?? "sen bitirene kadar" }
}

extension Trust.Mode {
    var name: String {
        switch self {
        case .ask: "Her adımda sor"
        case .smart: "Akıllı"
        case .full: "Tam yetki"
        }
    }

    /// What the owner can count on in this mode; `rule` in mac/src/core/guard.rs keeps it.
    var promise: String {
        switch self {
        case .ask: "Geri alınamayan ya da başkasını ilgilendiren her adımda onayını isterim."
        case .smart: "Açıkça istediğin şeyi yaparım. Emin değilsem, bir şey yayınlıyorsam ya da uygulama kuruyorsam sorarım."
        case .full: "İstediğin her şeyi sormadan yaparım. İstemediğin bir şeyi yine yapmam."
        }
    }
}
