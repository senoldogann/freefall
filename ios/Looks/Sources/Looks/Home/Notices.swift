import SwiftUI

/// Something short that the owner should know, for as long as it is true.
public enum Notice: Hashable, Sendable {
    /// Without the Mac there is only what the phone does by itself.
    case noMac
    /// The Mac thinks and has the app do things, but nobody can touch the screen.
    case afar
    /// Another VPN runs in place of ours. The page "Dışarıda" says what that means, and a touch opens it.
    case replaced(worksOutside: Bool)
    /// Something that will stop everything if nobody sees to it, in the words of the Mac.
    case warning(String)
    /// Nothing is asked at the moment, and until when, in words. A touch ends it.
    case fullTrust(end: String)

    /// Whether the owner may put it away. Not while things are done without asking him.
    public var canBePutAway: Bool {
        if case .fullTrust = self { false } else { true }
    }
}

/// A chip for each notice, or a card if it takes whole sentences.
struct Notices: View {
    let notices: [Notice]
    let endFullTrust: () -> Void
    let putAway: (Notice) -> Void
    // a draft for the pictures: nothing in the app calls it yet
    var openOutside: () -> Void = {}
    @Environment(\.look) private var look
    @Environment(\.multilineTextAlignment) private var alignment

    var body: some View {
        if !notices.isEmpty {
            let shape = look.corners[\.chip]
            VStack(alignment: alignment.asHorizontal, spacing: 8) {
                ForEach(notices, id: \.self) { notice in
                    switch notice {
                    case .noMac: closing(notice) { chip("Mac'ine bağlı değil", .warning).foregroundStyle(.alert) }.surface(.card, in: shape)
                    case .afar: closing(notice) { chip("Mobil veri: ekrana dokunamam", .globe).foregroundStyle(.signalText) }.surface(.card, in: shape)
                    case let .replaced(worksOutside):
                        closing(notice) {
                            Button(action: openOutside) {
                                HStack(spacing: 0) {
                                    chip(worksOutside ? "Dışarıda yavaş çalışırım" : "Dışarıda çalışamam", .place).foregroundStyle(.signalText).padding(.trailing, -6)
                                    Sign(.forward).typeset(\.label).foregroundStyle(.soft).dynamicTypeSize(...DynamicTypeSize.large).padding(.trailing, 26)
                                }
                                .frame(minHeight: 44)
                                .contentShape(.rect)
                            }
                            .buttonStyle(.plain)
                            .accessibilityHint("Dışarıda sayfasını açar")
                        }
                        .surface(.control, in: shape)
                    // what fits into one line takes no more room than that
                    case let .warning(text) where text.count <= 44: closing(notice) { chip(text, .warning).foregroundStyle(.alert) }.surface(.card, in: shape)
                    case let .warning(text):
                        closing(notice) { chip(text, .warning).foregroundStyle(.alert).multilineTextAlignment(.leading).padding(.vertical, 6).frame(maxWidth: .infinity, alignment: .leading) }
                            .surface(.card, in: shape)
                    case let .fullTrust(end):
                        Button(action: endFullTrust) { chip("Tam yetki · \(end)", .unlock).foregroundStyle(.signalText).frame(minHeight: 44).contentShape(.rect) }
                            .buttonStyle(.plain)
                            .surface(.control, in: shape)
                            .accessibilityHint("Bitirir")
                    }
                }
            }
            .placed(.notices)
            .entering(\.entrance)
        }
    }

    /// With a cross behind it that puts it away.
    private func closing(_ notice: Notice, @ViewBuilder _ chip: () -> some View) -> some View {
        HStack(spacing: 0) {
            chip().padding(.trailing, -6)
            // as high as the words, but a thumb hits it above and below them, too. It leaves the room to the words where those are large
            Button { putAway(notice) } label: { Sign(.close).typeset(\.label).foregroundStyle(.soft).padding(.trailing, 14).contentShape(.rect.inset(by: -12)) }
                .buttonStyle(.plain)
                .dynamicTypeSize(...DynamicTypeSize.large)
                .accessibilityLabel("Kapat")
        }
    }

    private func chip(_ text: String, _ glyph: Glyph) -> some View {
        Label { Text(text) } icon: { Sign(glyph) }
            .labelStyle(.titleAndIcon)
            .typeset(\.label)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
    }
}
