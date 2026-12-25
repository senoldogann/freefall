import SwiftUI

struct HomeView: View {
    let assistant: Assistant
    @State private var isShowingSettings = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 24) {
                    if !assistant.isMacThere, !assistant.phase.isBusy { NoMac() }
                    if !assistant.phase.isBusy {
                        ForEach(assistant.notices, id: \.self) { Notice(text: $0) }
                    }
                    FullTrustChip(assistant: assistant)
                    TalkButton(assistant: assistant)
                    if let inquiry = assistant.inquiry {
                        Question(inquiry: inquiry)
                    } else {
                        Words(phase: assistant.phase, heard: assistant.heard, status: assistant.status)
                    }
                    if !assistant.phase.isBusy {
                        Allowing(hands: assistant.hands)
                        Past(turns: assistant.past, ask: assistant.ask)
                            .transition(.opacity.combined(with: .offset(y: 24)))
                    }
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
                .animation(.smooth, value: assistant.phase)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicators(.hidden)
            .mask { Fade().ignoresSafeArea(edges: .top) }
            .background { Sky(altitude: assistant.altitude, isMoving: assistant.phase.isBusy) }
            .safeAreaBar(edge: .bottom) { ControlBar(assistant: assistant) }
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Text("Freefall")
                        .font(.headline)
                        .fontWidth(.expanded)
                        .fixedSize()
                }
                .sharedBackgroundVisibility(.hidden)
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Ayarlar", systemImage: "gearshape") { isShowingSettings = true }
                }
            }
            .toolbarTitleDisplayMode(.inline)
            .sheet(isPresented: $isShowingSettings) { SettingsView(assistant: assistant) }
            .alert("Yeni bir Mac", isPresented: .constant(assistant.newcomer != nil)) {
                Button("İzin ver") { assistant.decide(onNewcomer: true) }
                Button("Reddet", role: .cancel) { assistant.decide(onNewcomer: false) }
            } message: {
                Text("Başka bir Mac bu iPhone'u yönetmek istiyor. Bunu sen başlatmadıysan reddet.")
            }
        }
        .sensoryFeedback(trigger: assistant.phase) { _, phase in
            switch phase {
            case .listening: .start
            case .landed: .success
            case .failed: .error
            case .asking: .warning
            case .idle, .working: nil
            }
        }
    }
}

/// Shown only while it is true: without the Mac there is only what the phone does by itself.
private struct NoMac: View {
    var body: some View {
        Label("Mac'ine bağlı değil", systemImage: "exclamationmark.triangle.fill")
            .font(.subheadline.weight(.medium))
            .foregroundStyle(Color(.signalText))
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .glassEffect(.regular, in: .rect(cornerRadius: 14))
    }
}

/// Something that will stop everything if nobody sees to it.
private struct Notice: View {
    let text: String

    var body: some View {
        Label(text, systemImage: "exclamationmark.triangle.fill")
            .font(.subheadline.weight(.medium))
            .foregroundStyle(Color(.signalText))
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(14)
            .glassEffect(.regular, in: .rect(cornerRadius: 18))
    }
}

/// Shown until iOS has asked for everything the phone can do by itself, which it does only once and only in here.
private struct Allowing: View {
    let hands: Hands
    @State private var missing: [Permission] = []
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack {
            if !missing.isEmpty {
                VStack(alignment: .leading, spacing: 14) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Alarm, takvim ve hatırlatmaları anında yapayım").font(.headline)
                        Text("Bir kere izin vermen yeterli. Mac'in kapalıyken de çalışır.").font(.subheadline).foregroundStyle(.soft)
                    }
                    Button(action: ask) {
                        Text("İzinleri ver").font(.headline).foregroundStyle(.white).frame(maxWidth: .infinity, minHeight: 48).contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .glassEffect(.regular.tint(Color(.signalDeep)).interactive(), in: .rect(cornerRadius: 16))
                }
                .padding(16)
                .glassEffect(.regular, in: .rect(cornerRadius: 24))
            }
        }
        .animation(.smooth, value: missing)
        .onChange(of: scenePhase, initial: true) { look() }
    }

    private func look() { missing = Permission.allCases.filter(\.canBeAsked) }

    private func ask() {
        Task {
            for permission in missing { await hands.ask(for: permission) }
            look()
        }
    }
}

/// What is asked, whom it concerns and, on its own, the very text that would go out.
private struct Question: View {
    let inquiry: Inquiry

    var body: some View {
        VStack(spacing: 14) {
            VStack(spacing: 4) {
                Text(inquiry.question).font(.title.weight(.semibold))
                Text(inquiry.place).font(.title3).foregroundStyle(.soft)
            }
            if !inquiry.content.isEmpty {
                Text(inquiry.content)
                    .font(.body)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(16)
                    .glassEffect(.regular, in: .rect(cornerRadius: 20))
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Lets the list vanish before it reaches the glass below it, where two texts would lie on top of each other.
private struct Fade: View {
    var body: some View {
        VStack(spacing: 0) {
            Color.black
            LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: 56)
        }
    }
}

/// The dial is the button: one tap to talk, another one when done.
private struct TalkButton: View {
    let assistant: Assistant
    @State private var problem: String?

    var body: some View {
        Button {
            Task { await talk() }
        } label: {
            Dial(assistant: assistant)
                .frame(maxWidth: 290)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(assistant.phase == .listening ? "Dinlemeyi bitir" : "Konuş")
        .accessibilityValue(Text(assistant.phase.title))
        .alert("Dinleyemiyorum", isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button("Tamam") { problem = nil }
        } message: { Text($0) }
    }

    private func talk() async {
        do {
            try await assistant.listen()
        } catch Ear.Failure.notAllowed {
            problem = "Mikrofona izin vermen gerekiyor: Ayarlar, Uygulamalar, Freefall, Mikrofon."
        } catch Ear.Failure.noTurkish {
            problem = "Bu iPhone'da Türkçe dikte bulunamadı."
        } catch {
            problem = "Mikrofon şu an başka bir uygulamada olabilir."
        }
    }
}

/// A glass instrument in front of the sky. Only this part is drawn again while the voice moves the needle.
private struct Dial: View {
    let assistant: Assistant

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: assistant.phase != .listening)) { _ in
            AltimeterFace(altitude: needle, isDetailed: true)
                .animation(assistant.phase == .listening ? .linear(duration: 0.09) : .spring(duration: 0.7, bounce: 0.25), value: needle)
        }
        .padding(10)
        .overlay {
            Image(systemName: assistant.phase.symbol)
                .font(.title2.weight(.bold))
                .foregroundStyle(assistant.phase == .idle ? Color.primary : Color(.signal))
                .contentTransition(.symbolEffect(.replace))
                .offset(y: 50)
        }
        .overlay { Rim(assistant: assistant) }
        .contentShape(.circle)
        .glassEffect(.regular.interactive(), in: .circle)
    }

    private var needle: Double {
        assistant.phase == .listening ? 0.04 + Double(assistant.level) * 0.86 : assistant.altitude
    }
}

/// The edge of the dial tells from afar what is going on: it swells with the voice, circles while something is being
/// done, and stands still in full orange when the owner has to decide.
private struct Rim: View {
    let assistant: Assistant
    @Environment(\.accessibilityReduceMotion) private var isStill

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: !assistant.phase.isBusy || isStill)) { timeline in
            let turn = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6
            switch assistant.phase {
            case .listening:
                let level = Double(assistant.level)
                Circle()
                    .strokeBorder(Color(.signal).opacity(0.55 + level * 0.45), lineWidth: 3 + level * 9)
                    .animation(.linear(duration: 0.09), value: level)
            case .working:
                Circle()
                    .inset(by: 2)
                    .trim(from: 0, to: 0.28)
                    .stroke(AngularGradient(colors: [Color(.signal).opacity(0), Color(.signal)], center: .center, startAngle: .zero, endAngle: .degrees(101)), style: StrokeStyle(lineWidth: 4, lineCap: .round))
                    .rotationEffect(.degrees(turn * 360 - 90))
            case .asking:
                Circle().strokeBorder(Color(.signal), lineWidth: 6)
            case .idle, .landed, .failed:
                EmptyView()
            }
        }
        .accessibilityHidden(true)
    }
}

/// For what matters less but still has to be read, on any part of the sky.
private extension ShapeStyle where Self == Color {
    static var soft: Color { .primary.opacity(0.68) }
}

private struct Words: View {
    let phase: Phase
    let heard: String
    let status: String

    var body: some View {
        VStack(spacing: 8) {
            switch phase {
            case .idle:
                Text("Dokun ve söyle").font(.title2.weight(.semibold))
                Text(status.isEmpty ? "Ya da telefonun arkasına iki kez vur" : status).foregroundStyle(.soft)
            case .listening:
                Text("Dinliyorum").font(.headline).foregroundStyle(Color(.signalText))
                Text(heard.isEmpty ? "…" : heard).font(.title2.weight(.semibold))
            case .working, .asking:
                Text(status == heard ? "Başlıyorum" : status).font(.headline).foregroundStyle(Color(.signalText))
                Text(heard).font(.title2.weight(.semibold))
            case .landed, .failed:
                Text(status).font(.title2.weight(.semibold))
                Text(heard).foregroundStyle(.soft)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, minHeight: 76, alignment: .top)
        .contentTransition(.opacity)
        .accessibilityElement(children: .combine)
    }
}

private struct Past: View {
    let turns: [Turn]
    let ask: (String) -> Void

    private static let ideas = ["Karanlık modu aç", "Yarın sabah 7'ye alarm kur", "Her sabah 8'de hava durumunu söyle"]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(turns.isEmpty ? "Şunları deneyebilirsin" : "Son yapılanlar")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.soft)
                .padding(.bottom, 4)
            if turns.isEmpty {
                ForEach(Self.ideas, id: \.self) { idea in
                    PastRow(request: idea, result: nil, hasWorked: true) { ask(idea) }
                }
            } else {
                ForEach(turns.prefix(4)) { turn in
                    PastRow(request: turn.request, result: turn.result, hasWorked: turn.hasWorked) { ask(turn.request) }
                }
            }
        }
    }
}

private struct PastRow: View {
    let request: String
    let result: String?
    let hasWorked: Bool
    let again: () -> Void

    var body: some View {
        Button(action: again) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(request)
                    if let result {
                        Label(result, systemImage: hasWorked ? "checkmark" : "exclamationmark.triangle")
                            .labelStyle(.titleAndIcon)
                            .font(.subheadline)
                            .foregroundStyle(hasWorked ? .soft : Color(.signalText))
                            .lineLimit(2)
                    }
                }
                Spacer(minLength: 0)
                Image(systemName: result == nil ? "arrow.up.right" : "arrow.clockwise")
                    .font(.subheadline)
                    .foregroundStyle(.soft)
                    .accessibilityHidden(true)
            }
            .padding(.vertical, 12)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint(result == nil ? "Yapar" : "Yeniden yapar")
        .overlay(alignment: .bottom) { Divider() }
    }
}

/// Everything one can do right now, in glass that flows from one shape into the next.
private struct ControlBar: View {
    let assistant: Assistant
    @Namespace private var glass
    @State private var text = ""

    private static let height: CGFloat = 54
    private static let shape = RoundedRectangle(cornerRadius: 20, style: .continuous)

    var body: some View {
        GlassEffectContainer(spacing: 10) {
            HStack(spacing: 10) {
                switch assistant.phase {
                case .asking:
                    wide("Vazgeç", nil, .regular) { assistant.answer(false) }
                        .glassEffectID("first", in: glass)
                    wide("\(assistant.inquiry?.yes ?? "Evet")", nil, .regular.tint(Color(.signalDeep))) { assistant.answer(true) }
                        .foregroundStyle(.white)
                        .glassEffectID("second", in: glass)
                case .listening, .working:
                    wide("Durdur", "stop.fill", .regular, action: assistant.stop)
                        .glassEffectID("first", in: glass)
                case .idle, .landed, .failed:
                    TextField("Ne yapayım?", text: $text, prompt: Text("Ya da yaz").foregroundStyle(Color.primary.opacity(0.7)))
                        .submitLabel(.send)
                        .onSubmit(send)
                        .padding(.horizontal, 18)
                        .frame(minHeight: Self.height)
                        .glassEffect(.regular.tint(Color(.ground).opacity(0.35)).interactive(), in: Self.shape)
                        .glassEffectID("first", in: glass)
                    if !text.isEmpty {
                        Button("Gönder", systemImage: "arrow.up", action: send)
                            .labelStyle(.iconOnly)
                            .font(.headline)
                            .foregroundStyle(.white)
                            .frame(width: Self.height, height: Self.height)
                            .contentShape(.rect)
                            .glassEffect(.regular.tint(Color(.signalDeep)).interactive(), in: Self.shape)
                            .glassEffectID("second", in: glass)
                            .buttonStyle(.plain)
                    }
                }
            }
        }
        .animation(.smooth(duration: 0.35), value: assistant.phase)
        .animation(.smooth(duration: 0.25), value: text.isEmpty)
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
    }

    private func wide(_ title: LocalizedStringKey, _ symbol: String?, _ kind: Glass, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if let symbol { Image(systemName: symbol) }
                Text(title)
            }
            .font(.headline)
            .frame(maxWidth: .infinity, minHeight: Self.height)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .glassEffect(kind.interactive(), in: Self.shape)
    }

    private func send() {
        assistant.ask(text)
        text = ""
    }
}

#Preview { HomeView(assistant: .shared) }
