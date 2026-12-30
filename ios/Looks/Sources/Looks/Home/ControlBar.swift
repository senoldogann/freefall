import SwiftUI

/// Everything one can do right now, on glass that flows from one shape into the next.
struct ControlBar: View {
    /// Nil if nothing can be added.
    let tray: AttachmentTray?
    let flight: Flight
    let actions: HomeActions
    /// Nil if there is none, or nothing that can be done with it.
    let answer: OpenAnswer?
    let isListeningOn: Bool
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize
    @Namespace private var glass
    @State private var text = ""
    @FocusState private var isWriting: Bool

    private static let height: CGFloat = 54

    var body: some View {
        let shape = look.corners[\.control]
        // two answers next to each other do not fit once the text is very large
        let row = textSize.isAccessibilitySize && flight.phase == .asking ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
        VStack(spacing: 2) {
            if let answer { AnswerKeys(answer: answer, actions: actions).placed(.answerKeys).transition(.opacity) }
            if let tray, !flight.phase.isBusy {
                Attachments(tray: tray, act: actions.attach)
            }
            GlassEffectContainer(spacing: 10) { row {
                switch flight.phase {
                case .asking:
                    wide(flight.inquiry?.no ?? Inquiry.goBack, nil) { actions.answer(false) }.surface(.control, in: shape).glassEffectID("first", in: glass)
                    wide(flight.inquiry?.yes ?? localized("Evet"), nil) { actions.answer(true) }
                        .foregroundStyle(.onDeep)
                        .surface(.main, in: shape)
                        .glassEffectID("second", in: glass)
                case .listening, .working:
                    wide(localized("Durdur"), .stop, action: actions.stop).surface(.control, in: shape).glassEffectID("first", in: glass)
                case .idle, .landed, .failed:
                    if let tray, tray.canAdd {
                        Button {
                            isWriting = false
                            actions.beginWriting()
                            actions.attach(.menu)
                        } label: {
                            Sign(tray.mode == .choosing ? .close : .plus)
                                .typeset(\.heading)
                                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                                .foregroundStyle(.signalText)
                                .frame(width: Self.height, height: Self.height)
                                .contentShape(.rect)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(tray.mode == .choosing ? localized("Kapat") : localized("Ek ekle"))
                        .surface(.control, in: shape)
                        .placed(.add)
                    }
                    WritingField(text: $text, isListeningOn: isListeningOn, send: send, isWriting: $isWriting)
                        .padding(.horizontal, 18)
                        .padding(.vertical, 6)
                        .frame(maxWidth: .infinity, minHeight: Self.height, alignment: .leading)
                        .placed(.field)
                        .surface(.field, in: shape)
                        .glassEffectID("first", in: glass)
                    if !text.isEmpty || tray?.items.isEmpty == false {
                        key(localized("Gönder"), .send, action: send).disabled(!canSend).surface(.main, in: shape).glassEffectID("second", in: glass)
                    } else if flight.phase != .idle {
                        key(localized("Konuş"), .microphone, action: actions.talk).surface(.main, in: shape).glassEffectID("second", in: glass)
                    }
                }
            } }
        }
        .multilineTextAlignment(.center)
        .onChange(of: isWriting) { _, isWriting in if isWriting { actions.beginWriting() } }
        .animation(look.motion.quick, value: flight.phase)
        .animation(look.motion.quick, value: text.isEmpty)
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
    }

    private func wide(_ title: String, _ glyph: Glyph?, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if let glyph { Sign(glyph) }
                Text(title)
            }
            .typeset(\.heading)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, minHeight: Self.height)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }

    private func key(_ name: String, _ glyph: Glyph, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label { Text(name) } icon: { Sign(glyph) }
                .labelStyle(.iconOnly)
                .typeset(\.heading)
                // a sign, as large as its key has room for
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .foregroundStyle(.onDeep)
                .frame(minWidth: Self.height, minHeight: Self.height)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
    }

    private var canSend: Bool { tray?.mode != .loading && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    private func send() {
        guard canSend else { return }
        actions.submit(text)
        text = ""
    }
}

private struct WritingField: View {
    @Binding var text: String
    let isListeningOn: Bool
    let send: () -> Void
    var isWriting: FocusState<Bool>.Binding
    #if os(macOS)
    // the prompt of a text field on the Mac takes no colour
    private let isPicture = true
    #else
    @Environment(\.isPicture) private var isPicture
    #endif

    var body: some View {
        let hint = Text(isListeningOn ? localized("Dinliyorum, devam et") : localized("Ya da yaz")).foregroundStyle(.soft)
        if isPicture {
            hint.lineLimit(1).minimumScaleFactor(0.5)
        } else {
            TextField(localized("Ne yapayım?"), text: $text, prompt: hint)
                .textFieldStyle(.plain)
                .lineHeight(nil)
                .multilineTextAlignment(.leading)
                .submitLabel(.send)
                .focused(isWriting)
                .onSubmit(send)
        }
    }
}
