import SwiftUI

/// How large the letters of the chats and their list are: one value for all of them, as in T3 Code.
public enum ChatTextSize {
    /// Where it is stored.
    public static let key = "chatTextSize"
    public static let range = 11.0...22.0
    /// If he has chosen nothing.
    public static let usual = 16.0
}

/// A kind of text in a chat, in the list and in the choice of the model, in points at the usual size (`docs/superpowers/specs/2027-01-02-chats-design.md`: sizes come from T3 Code).
struct ChatCut: Sendable {
    let letters: CGFloat
    let line: CGFloat
    let weight: Font.Weight

    // the page of a chat
    static let answer = ChatCut(letters: 16, line: 23, weight: .regular)
    static let strong = ChatCut(letters: 16, line: 23, weight: .semibold)
    /// What he says, and the field he writes it in.
    static let said = ChatCut(letters: 16, line: 22, weight: .regular)
    static let step = ChatCut(letters: 14, line: 19, weight: .regular)
    static let fold = ChatCut(letters: 14, line: 19, weight: .medium)
    static let code = ChatCut(letters: 14, line: 20, weight: .regular)
    static let small = ChatCut(letters: 12, line: 16, weight: .regular)

    // the list
    static let rowTitle = ChatCut(letters: 16, line: 22, weight: .regular)
    /// Of a chat that is under way.
    static let rowTitleActive = ChatCut(letters: 16, line: 22, weight: .medium)
    /// What it is at, or how its last answer begins.
    static let rowLine = ChatCut(letters: 14, line: 19, weight: .regular)
    static let rowTime = ChatCut(letters: 13, line: 17, weight: .regular)
    static let groupName = ChatCut(letters: 16, line: 21, weight: .semibold)
    /// "Sürüyor", "Bugün", "Favoriler".
    static let heading = ChatCut(letters: 13, line: 17, weight: .semibold)

    // the choice of the model, and the sheet of a group
    static let modelTitle = ChatCut(letters: 16, line: 22, weight: .medium)
    static let modelSelected = ChatCut(letters: 16, line: 22, weight: .semibold)
    /// "Önerilen".
    static let badge = ChatCut(letters: 12, line: 15, weight: .semibold)
    static let option = ChatCut(letters: 16, line: 21, weight: .regular)
    static let optionValue = ChatCut(letters: 15, line: 20, weight: .regular)
    static let sheetTitle = ChatCut(letters: 17, line: 22, weight: .semibold)
    static let field = ChatCut(letters: 16, line: 21, weight: .regular)
}
extension EnvironmentValues {
    /// By how much everything that is text in a chat is larger than in the table of `ChatCut`. Distances stay as they are.
    @Entry var chatScale: CGFloat = 1
    /// Only letters that are far larger than usual need another arrangement.
    var isChatTall: Bool { chatScale > 1.6 }
}

extension View {
    /// Sets text the way this kind of text is set in a chat, in the family of the look.
    func chat(_ cut: ChatCut) -> some View { modifier(ChatSetting(cut: cut, isCode: false)) }

    /// The same where every letter is as wide as the others.
    func chatCode() -> some View { modifier(ChatSetting(cut: .code, isCode: true)) }

    /// Takes the size he has chosen for chats, times what iOS is set to.
    func chatSized() -> some View { modifier(ChatSizing()) }
}

private struct ChatSetting: ViewModifier {
    let cut: ChatCut
    let isCode: Bool
    @Environment(\.look) private var look
    @Environment(\.lettering) private var lettering
    @Environment(\.chatScale) private var scale

    func body(content: Content) -> some View {
        content
            .font(isCode ? .system(size: cut.letters * scale, weight: cut.weight, design: .monospaced) : lettering.font(Cut(look.type.body.family, .body, cut.weight), points: cut.letters * scale))
            .tracking(0)
            .lineHeight(.exact(points: cut.line * scale))
    }
}

private struct ChatSizing: ViewModifier {
    @AppStorage(ChatTextSize.key) private var size = ChatTextSize.usual
    @Environment(\.dynamicTypeSize) private var setting

    /// The largest letters of all would break every second word in two.
    private static let most: CGFloat = 2.5

    func body(content: Content) -> some View {
        let chosen = min(max(size, ChatTextSize.range.lowerBound), ChatTextSize.range.upperBound) / ChatTextSize.usual
        let system = TextScale.size(.body, setting).letters / TextScale.size(.body, .large).letters
        content.environment(\.chatScale, min(chosen * system, Self.most))
    }
}

/// Behind a chat: the ground of the look and no picture, so that nothing lies behind the words. At night it is nearly black.
struct ChatGround: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Rectangle().fill(.ground).overlay { if scheme == .dark { Rectangle().fill(Shade(0x000000, opacity: 0.45).color) } }
    }
}

/// The same ground over what scrolls below a bar, so that no word is seen behind another one. It ends softly where the page goes on.
struct ChatVeil: View {
    /// Where the bar is.
    let edge: VerticalEdge
    private static let soft: CGFloat = 20

    var body: some View {
        let isTop = edge == .top
        ChatGround()
            .mask {
                VStack(spacing: 0) {
                    if isTop { Rectangle() }
                    LinearGradient(colors: [Shade(0x000000, opacity: 1).color, .clear], startPoint: isTop ? .top : .bottom, endPoint: isTop ? .bottom : .top).frame(height: Self.soft)
                    if !isTop { Rectangle() }
                }
            }
            .padding(isTop ? .bottom : .top, -Self.soft / 2)
            .ignoresSafeArea(edges: isTop ? .top : .bottom)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// A sign beside a text of a chat, as large as its letters and in the middle of its first line.
struct ChatSign: View {
    let glyph: Glyph
    let cut: ChatCut
    @Environment(\.chatScale) private var scale

    var body: some View {
        Sign(glyph).chat(cut).lineHeight(nil).frame(width: 20 * max(scale, 1), height: cut.line * scale)
    }
}
