import SwiftUI

struct HomeView: View {
    let assistant: Assistant

    var body: some View {
        VStack(spacing: 0) {
            ConnectionLine(isMacThere: assistant.isMacThere)
            ScrollView {
                VStack(spacing: 28) {
                    TalkButton(assistant: assistant)
                    Words(phase: assistant.phase, heard: assistant.heard, status: assistant.status)
                    if !assistant.phase.isBusy { Past(turns: assistant.past, ask: assistant.ask) }
                }
                .padding(.horizontal, 20)
                .padding(.top, 12)
                .padding(.bottom, 24)
                .animation(.snappy, value: assistant.phase)
            }
            .scrollBounceBehavior(.basedOnSize)
            if assistant.phase == .asking {
                YesOrNo(answer: assistant.answer)
            } else {
                Composer(phase: assistant.phase, ask: assistant.ask, stop: assistant.stop)
            }
        }
        .background(Color(.ground))
        .alert("Yeni bir Mac", isPresented: .constant(assistant.newcomer != nil)) {
            Button("İzin ver") { assistant.decide(onNewcomer: true) }
            Button("Reddet", role: .cancel) { assistant.decide(onNewcomer: false) }
        } message: {
            Text("Başka bir Mac bu iPhone'u yönetmek istiyor. Bunu sen başlatmadıysan reddet.")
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

private struct ConnectionLine: View {
    let isMacThere: Bool

    var body: some View {
        HStack {
            Text("Freefall")
                .font(.headline)
                .fontWidth(.expanded)
            Spacer()
            Label(isMacThere ? "Mac bağlı" : "Mac bekleniyor", systemImage: isMacThere ? "laptopcomputer" : "laptopcomputer.slash")
                .font(.subheadline)
                .foregroundStyle(isMacThere ? .primary : .secondary)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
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
            Altimeter(phase: assistant.phase, steps: assistant.steps, level: { assistant.level })
                .frame(maxWidth: 300)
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
            problem = "Mikrofona izin vermen gerekiyor: Ayarlar, Freefall, Mikrofon."
        } catch Ear.Failure.noTurkish {
            problem = "Bu iPhone'da Türkçe dikte bulunamadı."
        } catch {
            problem = "Mikrofon şu an başka bir uygulamada olabilir."
        }
    }
}

private struct Words: View {
    let phase: Phase
    let heard: String
    let status: String

    var body: some View {
        VStack(spacing: 10) {
            switch phase {
            case .idle:
                Text("Dokun ve söyle")
                    .font(.title2.weight(.semibold))
                if !status.isEmpty { Text(status).foregroundStyle(.secondary) }
            case .listening:
                Text(heard.isEmpty ? "Dinliyorum" : heard)
                    .font(.title2.weight(.semibold))
                    .foregroundStyle(heard.isEmpty ? .secondary : .primary)
            case .working:
                Text(heard).font(.title2.weight(.semibold))
                Text(status == heard ? "Başlıyorum" : status).foregroundStyle(.secondary)
            case .asking:
                Text(status).font(.title2.weight(.semibold))
            case .landed, .failed:
                Text(status).font(.title2.weight(.semibold))
                Text(heard).foregroundStyle(.secondary)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, minHeight: 72, alignment: .top)
        .contentTransition(.opacity)
        .accessibilityElement(children: .combine)
    }
}

private struct Past: View {
    let turns: [Turn]
    let ask: (String) -> Void

    private static let ideas = ["Karanlık modu aç", "Yarın sabah 7'ye alarm kur", "Pil sağlığım yüzde kaç?"]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(turns.isEmpty ? "Şunları deneyebilirsin" : "Son yapılanlar")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
                .padding(.bottom, 6)
            if turns.isEmpty {
                ForEach(Self.ideas, id: \.self) { idea in
                    PastRow(request: idea, result: nil, hasWorked: true) { ask(idea) }
                }
            } else {
                ForEach(turns.prefix(8)) { turn in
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
                    Text(request).foregroundStyle(.primary)
                    if let result {
                        Text(result)
                            .font(.subheadline)
                            .foregroundStyle(hasWorked ? AnyShapeStyle(.secondary) : AnyShapeStyle(Color(.signalText)))
                            .lineLimit(2)
                    }
                }
                Spacer(minLength: 0)
                Image(systemName: result == nil ? "arrow.up.right" : "arrow.clockwise")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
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

/// For steps that cannot be undone.
private struct YesOrNo: View {
    let answer: (Bool) -> Void

    var body: some View {
        HStack(spacing: 12) {
            Button("Hayır") { answer(false) }
                .frame(maxWidth: .infinity, minHeight: 54)
                .background(Color(.field), in: .rect(cornerRadius: 14))
            Button("Evet") { answer(true) }
                .frame(maxWidth: .infinity, minHeight: 54)
                .foregroundStyle(.white)
                .background(Color(.signalDeep), in: .rect(cornerRadius: 14))
        }
        .font(.headline)
        .buttonStyle(.plain)
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
    }
}

private struct Composer: View {
    let phase: Phase
    let ask: (String) -> Void
    let stop: () -> Void
    @State private var text = ""

    var body: some View {
        HStack(spacing: 10) {
            if phase.isBusy {
                Button("Durdur", systemImage: "stop.fill", action: stop)
                    .font(.headline)
                    .frame(maxWidth: .infinity, minHeight: 50)
                    .foregroundStyle(.white)
                    .background(Color(.signalDeep), in: .rect(cornerRadius: 14))
            } else {
                TextField("Yazarak söyle", text: $text)
                    .submitLabel(.send)
                    .onSubmit(send)
                    .padding(.horizontal, 16)
                    .frame(minHeight: 50)
                    .background(Color(.field), in: .rect(cornerRadius: 14))
                Button("Gönder", systemImage: "arrow.up", action: send)
                    .labelStyle(.iconOnly)
                    .font(.headline)
                    .frame(width: 50, height: 50)
                    .foregroundStyle(.white)
                    .background(Color(.signalDeep), in: .rect(cornerRadius: 14))
                    .opacity(text.isEmpty ? 0.45 : 1)
                    .disabled(text.isEmpty)
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
    }

    private func send() {
        ask(text)
        text = ""
    }
}

#Preview("Boş") { HomeView(assistant: .shared) }
