import SwiftUI

/// Header row of a group of chats: chevron, tinted sign, name, active cue when anything inside is running, count and overflow menu.
struct ChatGroupRow: View {
    let group: ChatGroup
    let count: Int
    let standing: ChatListState.GroupStanding
    let actions: ChatListActions
    @Environment(\.colors) private var colors
    @Environment(\.look) private var look
    @Environment(\.chatScale) private var scale

    var body: some View {
        HStack(spacing: 0) {
            Button {
                withAnimation(look.motion.quick) { actions.toggleGroup(group.id) }
            } label: {
                HStack(spacing: 8) {
                    Sign(group.isOpen ? .unfold : .forward)
                        .font(.system(size: 11 * scale, weight: .semibold))
                        .lineHeight(nil)
                        .foregroundStyle(.soft)
                        .frame(width: 20, alignment: .leading)
                    Sign(group.glyph)
                        .font(.system(size: 20 * scale, weight: .medium))
                        .lineHeight(nil)
                        .foregroundStyle(group.tint.color(in: colors))
                        .frame(width: max(20, 20 * scale), alignment: .center)
                    Text(group.name)
                        .chat(.groupName)
                        .foregroundStyle(count == 0 ? .soft : .ink)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if standing != .quiet {
                        Circle()
                            .fill(standing == .asking ? AnyShapeStyle(.warning) : AnyShapeStyle(.signal))
                            .frame(width: 7, height: 7)
                            .accessibilityLabel(standing == .asking ? localized("Seni bekleyen sohbet var") : localized("Süren sohbet var"))
                    }
                    Text("\(count)")
                        .chat(.rowTime)
                        .monospacedDigit()
                        .foregroundStyle(.soft)
                }
                .padding(.leading, 20)
                .padding(.trailing, 6)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
            }
            .buttonStyle(RowStyle())
            .accessibilityValue(group.isOpen ? localized("Açık") : localized("Kapalı"))
            .contextMenu { menuItems }

            Menu { menuItems } label: {
                Sign(.more)
                    .font(.system(size: 15 * min(scale, 1.3), weight: .medium))
                    .lineHeight(nil)
                    .foregroundStyle(.soft)
                    .frame(width: 44, height: 48)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .padding(.trailing, 4)
            .accessibilityLabel(localized("Grup seçenekleri: \(group.name)"))
        }
        .padding(.top, 2)
    }

    @ViewBuilder
    private var menuItems: some View {
        Button { actions.renameGroup(group) } label: {
            Label { Text(localized("Yeniden adlandır")) } icon: { Sign(.pencil) }
        }
        Button { actions.editGroup(group) } label: {
            Label { Text(localized("Simge ve renk")) } icon: { Sign(.palette) }
        }
        Button(role: .destructive) { actions.ungroup(group) } label: {
            Label { Text(localized("Grubu dağıt")) } icon: { Sign(.trash) }
        }
    }
}
