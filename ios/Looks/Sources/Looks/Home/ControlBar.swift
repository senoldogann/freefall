import SwiftUI

/// Everything one can do right now, on glass that flows from one shape into the next.
struct ControlBar: View {
    let flight: Flight
    let actions: HomeActions
    let writing: WritingFocus
    /// Nil as long as nothing is unfolded.
    let answer: OpenAnswer?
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
            GlassEffectContainer(spacing: 10) { row {
                switch flight.phase {
                case .asking:
                    wide("Vazgeç", nil) { actions.answer(false) }.surface(.control, in: shape).glassEffectID("first", in: glass)
                    wide(flight.inquiry?.yes ?? "Evet", nil) { actions.answer(true) }
                        .foregroundStyle(.onDeep)
                        .surface(.main, in: shape)
                        .glassEffectID("second", in: glass)
                case .listening, .working:
                    wide("Durdur", .stop, action: actions.stop).surface(.control, in: shape).glassEffectID("first", in: glass)
                case .idle, .landed, .failed:
                    WritingField(text: $text, send: send, isWriting: $isWriting)
                        .padding(.horizontal, 18)
                        .padding(.vertical, 6)
                        .frame(maxWidth: .infinity, minHeight: Self.height, alignment: .leading)
                        .surface(.field, in: shape)
                        .glassEffectID("first", in: glass)
                    if !text.isEmpty {
                        key("Gönder", .send, action: send).surface(.main, in: shape).glassEffectID("second", in: glass)
                    } else if answer != nil {
                        key("Konuş", .microphone, action: actions.talk).surface(.main, in: shape).glassEffectID("second", in: glass)
                    }
                }
            } }
        }
        .multilineTextAlignment(.center)
        .animation(look.motion.quick, value: flight.phase)
        .animation(look.motion.quick, value: text.isEmpty)
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .onChange(of: writing.pulse) { _, _ in isWriting = true }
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
    }

    private func send() {
        actions.ask(text)
        text = ""
    }
}

private struct WritingField: View {
    @Binding var text: String
    let send: () -> Void
    var isWriting: FocusState<Bool>.Binding
    #if os(macOS)
    // the prompt of a text field on the Mac takes no colour
    private let isPicture = true
    #else
    @Environment(\.isPicture) private var isPicture
    #endif

    var body: some View {
        let hint = Text("Ya da yaz").foregroundStyle(.soft)
        if isPicture {
            hint
        } else {
            TextField("Ne yapayım?", text: $text, prompt: hint)
                .textFieldStyle(.plain)
                .lineHeight(nil)
                .multilineTextAlignment(.leading)
                .submitLabel(.send)
                .focused(isWriting)
                .onSubmit(send)
        }
    }
}
