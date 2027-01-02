import SwiftUI

/// What is asked, right above the field. Yes and no are only its keys: what he writes below is never taken for one.
struct InquiryCard: View {
    let inquiry: Inquiry
    /// He has agreed in words. Only the key does that.
    let needsKey: Bool
    let answer: (Bool) -> Void
    @State private var goesOn = false
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.isChatTall) private var isTall

    /// What is asked has to be read to its end. So much of it is seen at once, and the rest by scrolling.
    private var highest: CGFloat { isTall ? 340 : 260 }
    private static let fade: CGFloat = 28

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ScrollView { words }
                .scrollBounceBehavior(.basedOnSize)
                .onScrollGeometryChange(for: Bool.self) { $0.contentSize.height - $0.visibleRect.maxY > 1 } action: { goesOn = $1 }
                // a line that vanishes says that it goes on
                .mask {
                    VStack(spacing: 0) {
                        Rectangle()
                        LinearGradient(colors: [Shade(0x000000, opacity: 1).color, .clear], startPoint: .top, endPoint: .bottom).frame(height: goesOn ? Self.fade : 0)
                    }
                }
                .frame(maxHeight: highest)
                .fixedSize(horizontal: false, vertical: true)
            if needsKey {
                Text(localized("Onaylamak için “\(inquiry.yes)” tuşuna bas.")).chat(.step).foregroundStyle(.warning).padding(.horizontal, 2).transition(.opacity)
            }
            let row = isTall ? AnyLayout(VStackLayout(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
            row {
                key(inquiry.no, ground: .quiet, ink: .ink) { answer(false) }
                key(inquiry.yes, ground: .deep, ink: .onDeep) { answer(true) }
            }
        }
        .padding(14)
        .surface(.card, in: look.corners[\.card])
        .overlay {
            look.corners[\.card]
                .strokeBorder(colors[\.alerts.warning].opacity(look.surface == .solid ? 1 : 0.65), lineWidth: look.surface == .solid ? 1.5 : 1)
                .allowsHitTesting(false)
        }
        .accessibilityElement(children: .contain)
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(inquiry.question).chat(.strong).accessibilityAddTraits(.isHeader)
            if !inquiry.place.isEmpty { Text(inquiry.place).chat(.step).foregroundStyle(.soft) }
            if !inquiry.content.isEmpty { Text(inquiry.content).chat(.answer).padding(.top, 2) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 2)
    }

    private func key(_ name: String, ground: Ink, ink: Ink, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(name)
                .chat(.strong)
                .multilineTextAlignment(.center)
                .foregroundStyle(ink)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(ground, in: look.corners[\.button])
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
