import SwiftUI

/// The four top-level pages of Freefall.
public enum ChatsTab: String, CaseIterable, Identifiable, Hashable, Sendable {
    case chats, plans, memory, settings

    public var id: Self { self }

    public var title: String {
        switch self {
        case .chats: localized("Sohbetler")
        case .plans: localized("Planlananlar")
        case .memory: localized("Hafıza")
        case .settings: localized("Ayarlar")
        }
    }

    public var glyph: Glyph {
        switch self {
        case .chats: .chat
        case .plans: .calendar
        case .memory: .memory
        case .settings: .gear
        }
    }
}

/// Whether the chats sign in the bar carries an amber dot for something waiting on the owner.
public enum ChatsAttention: Hashable, Sendable {
    case none
    case waiting
}

/// The floating glass bar under all four pages, with a round key for a new chat beside it.
public struct ChatsBar: View {
    private let selected: ChatsTab
    private let attention: ChatsAttention
    private let select: (ChatsTab) -> Void
    private let newChat: () -> Void
    @Namespace private var pill
    @Environment(\.look) private var look

    private static let barHeight: CGFloat = 62

    public init(
        selected: ChatsTab,
        attention: ChatsAttention,
        select: @escaping (ChatsTab) -> Void,
        newChat: @escaping () -> Void
    ) {
        self.selected = selected
        self.attention = attention
        self.select = select
        self.newChat = newChat
    }

    public var body: some View {
        HStack(spacing: 12) {
            HStack(spacing: 0) {
                ForEach(ChatsTab.allCases) { tab in
                    tabButton(tab)
                }
            }
            .padding(4)
            .frame(height: Self.barHeight)
            .surface(.card, in: .capsule)

            Button(action: newChat) {
                Sign(.compose)
                    .font(.system(size: 21, weight: .medium))
                    .foregroundStyle(.ink)
                    .frame(width: Self.barHeight, height: Self.barHeight)
                    .contentShape(.circle)
                    .surface(.control, in: .circle)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(localized("Yeni sohbet"))
        }
        // as in iOS's own tab bar, the bar keeps its 62 pt height at every text size
        .dynamicTypeSize(.large)
        .padding(.horizontal, 20)
        .padding(.top, 16)
        .padding(.bottom, 6)
        .background(alignment: .bottom) {
            // the list lies on the ground of a chat, the other pages on that of the look
            Group { if selected == .chats { ChatGround() } else { Rectangle().fill(.ground) } }
                .mask { LinearGradient(colors: [.clear, Shade(0x000000, opacity: 0.92).color, Shade(0x000000, opacity: 1).color], startPoint: .top, endPoint: .bottom) }
                .ignoresSafeArea(edges: .bottom)
                .allowsHitTesting(false)
            // nobody is told of a shape anyway; hidden from VoiceOver it became an element without a name (iOS 27.2)
        }
    }

    private func tabButton(_ tab: ChatsTab) -> some View {
        let isSelected = tab == selected
        return Button {
            withAnimation(look.motion.quick) { select(tab) }
        } label: {
            ZStack {
                if isSelected {
                    Capsule()
                        .fill(.quiet)
                        .matchedGeometryEffect(id: "selectedTab", in: pill)
                }
                Sign(tab.glyph)
                    .font(.system(size: 20, weight: isSelected ? .semibold : .medium))
                    .foregroundStyle(isSelected ? AnyShapeStyle(.signalText) : AnyShapeStyle(.ink.opacity(0.75)))
                    .overlay(alignment: .topTrailing) {
                        if tab == .chats, attention == .waiting {
                            Circle()
                                .fill(.warning)
                                .frame(width: 8, height: 8)
                                .offset(x: 4, y: -3)
                        }
                    }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.capsule)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(tab.title)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityValue(tab == .chats && attention == .waiting ? localized("Seni bekliyor") : "")
    }
}
