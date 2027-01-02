import SwiftUI

/// Where a chat row sits: loose on the list, or hanging off a group's tree line.
enum ChatRowPlacement: Equatable {
    enum TreePosition: Equatable { case middle, last }

    case standalone
    case grouped(TreePosition)
}

/// One chat in the list: title, its line below, optional group sign when under way, time or live clock at the right.
struct ChatListRow: View {
    let row: ChatRow
    let placement: ChatRowPlacement
    /// Shown small and tinted before the time when an active row belongs to a group.
    let badgeGroup: ChatGroup?
    let groups: [ChatGroup]
    let now: Date
    /// Whether he has marked it. Nil while he marks none.
    let isChosen: Bool?
    let actions: ChatListActions
    @State private var isMoving = false
    @Environment(\.calendar) private var calendar
    @Environment(\.colors) private var colors
    @Environment(\.chatScale) private var scale
    @Environment(\.isChatTall) private var isTall

    private static let margin: CGFloat = 20
    private static let treeIndent: CGFloat = 44

    var body: some View {
        if let isChosen {
            Button { actions.choose(.toggle(row.id)) } label: {
                HStack(spacing: 14) {
                    ChosenSign(isChosen: isChosen)
                    content
                }
                .padding(.leading, Self.margin)
                .padding(.trailing, Self.margin)
                .padding(.vertical, 9)
                .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
                .background(isChosen ? AnyShapeStyle(.quiet) : AnyShapeStyle(.clear))
            }
            .buttonStyle(RowStyle())
            .contentShape(.rect)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(isChosen ? .isSelected : [])
        } else {
            plain
        }
    }

    private var plain: some View {
        Button { actions.open(row) } label: {
            content
                .padding(.leading, leadingInset)
                .padding(.trailing, Self.margin)
                .padding(.vertical, 9)
                .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
                .overlay(alignment: .leading) {
                    if case let .grouped(position) = placement {
                        TreeRail(position: position)
                    }
                }
        }
        .buttonStyle(RowStyle())
        .contentShape(.rect)
        .contextMenu {
            Button { actions.renameChat(row) } label: {
                Label { Text(localized("Yeniden adlandır")) } icon: { Sign(.pencil) }
            }
            Menu {
                ForEach(groups) { group in
                    Button { actions.moveChat(row, group.id) } label: {
                        Label { Text(group.name) } icon: { Sign(group.glyph) }
                    }
                }
                if row.group != nil {
                    Button { actions.moveChat(row, nil) } label: {
                        Label { Text(localized("Gruptan çıkar")) } icon: { Sign(.close) }
                    }
                }
                Button { actions.newGroup(row) } label: {
                    Label { Text(localized("Yeni grup")) } icon: { Sign(.plus) }
                }
            } label: {
                Label { Text(localized("Gruba taşı")) } icon: { Sign(.folder) }
            }
            Button { actions.choose(.begin(row.id)) } label: {
                Label { Text(localized("Seç")) } icon: { Sign(.check) }
            }
            Button(role: .destructive) { actions.delete(row) } label: {
                Label { Text(localized("Sil")) } icon: { Sign(.trash) }
            }
        }
        #if os(iOS)
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button(role: .destructive) { actions.delete(row) } label: {
                Label { Text(localized("Sil")) } icon: { Sign(.trash) }
            }
        }
        .swipeActions(edge: .leading, allowsFullSwipe: false) {
            Button { isMoving = true } label: {
                Label { Text(localized("Gruba taşı")) } icon: { Sign(.folder) }
            }
        }
        #endif
        .confirmationDialog(localized("Gruba taşı"), isPresented: $isMoving, titleVisibility: .visible) {
            ForEach(groups) { group in
                Button(group.name) { actions.moveChat(row, group.id) }
            }
            if row.group != nil {
                Button(localized("Gruptan çıkar")) { actions.moveChat(row, nil) }
            }
            Button(localized("Yeni grup")) { actions.newGroup(row) }
            Button(localized("Vazgeç"), role: .cancel) {}
        }
        .accessibilityElement(children: .combine)
        .accessibilityAction(named: localized("Yeniden adlandır")) { actions.renameChat(row) }
        .accessibilityAction(named: localized("Gruba taşı")) { isMoving = true }
        .accessibilityAction(named: localized("Sil")) { actions.delete(row) }
    }

    private var leadingInset: CGFloat {
        switch placement {
        case .standalone: Self.margin
        case .grouped: Self.treeIndent
        }
    }

    /// Finished rows inside a group recede into the calmer tone; active or brand-new rows stay prominent.
    private var titleTone: Ink {
        if case .grouped = placement, !row.standing.isUnderWay, row.standing != .new {
            return .soft
        }
        return .ink
    }

    private var titleCut: ChatCut {
        row.standing.isUnderWay ? .rowTitleActive : .rowTitle
    }

    @ViewBuilder
    private var content: some View {
        VStack(alignment: .leading, spacing: 3) {
            let header = isTall
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2))
                : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 10))
            header {
                Text(row.title)
                    .chat(titleCut)
                    .foregroundStyle(titleTone)
                    .lineLimit(isTall ? 2 : 1)
                    .truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading)
                trailingStamp
            }
            let secondLine = ChatStandingLine.text(for: row.standing, line: row.line)
            if !secondLine.isEmpty || ChatStandingLine.glyph(for: row.standing) != nil {
                ChatStandingLine(standing: row.standing, line: row.line)
            }
        }
    }

    @ViewBuilder
    private var trailingStamp: some View {
        HStack(alignment: .center, spacing: 6) {
            if let badgeGroup {
                Sign(badgeGroup.glyph)
                    .font(.system(size: 13 * scale, weight: .medium))
                    .lineHeight(nil)
                    .foregroundStyle(badgeGroup.tint.color(in: colors))
                    .accessibilityLabel(badgeGroup.name)
            }
            if let since = row.standing.since {
                ElapsedClock(since: since, referenceNow: now)
                    .chat(.rowTime)
                    .foregroundStyle(ChatStandingLine.tone(for: row.standing))
            } else {
                Text(ChatListState.rowTime(of: row.at, now: now, in: calendar))
                    .chat(.rowTime)
                    .monospacedDigit()
                    .foregroundStyle(.soft)
                    .fixedSize()
            }
        }
    }
}

/// The round mark before a chat while he chooses several.
private struct ChosenSign: View {
    let isChosen: Bool
    @Environment(\.chatScale) private var scale

    var body: some View {
        let side = 22 * min(scale, 1.4)
        ZStack {
            if isChosen {
                Circle().fill(.signal)
                Sign(.check)
                    .font(.system(size: side * 0.52, weight: .bold))
                    .lineHeight(nil)
                    .dynamicTypeSize(.large)
                    .foregroundStyle(.onSignal)
            } else {
                Circle().strokeBorder(.soft.opacity(0.7), lineWidth: 1.5)
            }
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

/// The quiet tree branch at the left of grouped chat rows, matching T3 Code's 4 pt curved elbow.
private struct TreeRail: View {
    let position: ChatRowPlacement.TreePosition

    private static let railX: CGFloat = 26
    private static let elbowWidth: CGFloat = 9
    private static let radius: CGFloat = 4

    var body: some View {
        GeometryReader { proxy in
            let midY = proxy.size.height * 0.5
            let endY = proxy.size.height
            Path { path in
                // vertical trunk from top into the rounded elbow
                path.move(to: CGPoint(x: Self.railX, y: 0))
                path.addLine(to: CGPoint(x: Self.railX, y: max(midY - Self.radius, 0)))
                path.addQuadCurve(
                    to: CGPoint(x: Self.railX + Self.radius, y: midY),
                    control: CGPoint(x: Self.railX, y: midY)
                )
                path.addLine(to: CGPoint(x: Self.railX + Self.elbowWidth, y: midY))
                if position == .middle {
                    path.move(to: CGPoint(x: Self.railX, y: max(midY - Self.radius, 0)))
                    path.addLine(to: CGPoint(x: Self.railX, y: endY))
                }
            }
            .stroke(.line, style: StrokeStyle(lineWidth: 1, lineCap: .round, lineJoin: .round))
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
