import SwiftUI

/// The first page of Freefall: running chats, the owner's groups, and finished chats by day.
public struct ChatListScreen: View {
    private let state: ChatListState
    private let actions: ChatListActions
    @FocusState private var isSearchFocused: Bool

    public init(state: ChatListState, actions: ChatListActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        ChatListBody(
            state: state,
            actions: actions,
            isSearchFocused: $isSearchFocused
        )
        .chatSized()
    }
}

private struct ChatListBody: View {
    let state: ChatListState
    let actions: ChatListActions
    var isSearchFocused: FocusState<Bool>.Binding
    @Environment(\.calendar) private var calendar
    @Environment(\.look) private var look
    @Environment(\.lettering) private var lettering
    @Environment(\.chatScale) private var scale
    @Environment(\.pixelLength) private var hair

    private static let margin: CGFloat = 20

    var body: some View {
        VStack(spacing: 0) {
            header
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if !state.notices.isEmpty {
                        Notices(notices: state.notices, endFullTrust: actions.endFullTrust, putAway: actions.putAway)
                            .multilineTextAlignment(.leading)
                            .padding(.horizontal, Self.margin)
                            .padding(.top, 4)
                            .padding(.bottom, 12)
                    }
                    if state.needsPermission {
                        PermissionCard(isShown: true, allow: actions.allow).padding(.horizontal, Self.margin).padding(.bottom, 12)
                    }
                    content
                }
                // room so the last row clears the floating bar at the foot
                .padding(.bottom, 96)
            }
            .modifier(ChatListSwipes())
        }
        .overlay(alignment: .bottom) { if let chosen = state.chosen { ChosenChatsBar(count: chosen.count, endsWork: state.underWay.contains { chosen.contains($0.id) }) { actions.choose(.delete) }.transition(.opacity) } }
        .background { ChatGround().ignoresSafeArea().accessibilityHidden(true) }
        .animation(look.motion.flow, value: animationKey)
    }

    private var animationKey: AnimationKey {
        AnimationKey(
            isSearching: state.isSearching,
            openGroups: state.groups.map { "\($0.id.uuidString):\($0.isOpen)" },
            groupsOfRows: state.rows.map { "\($0.id.uuidString):\($0.group?.uuidString ?? "")" },
            isOlderOpen: state.isOlderOpen,
            isChoosing: state.isChoosing
        )
    }

    private struct AnimationKey: Equatable {
        let isSearching: Bool
        let openGroups: [String]
        let groupsOfRows: [String]
        let isOlderOpen: Bool
        let isChoosing: Bool
    }

    @ViewBuilder
    private var header: some View {
        if let chosen = state.chosen {
            choosingBar(chosen.count)
                .padding(.horizontal, Self.margin)
                .padding(.vertical, 6)
                .frame(minHeight: 56)
                .transition(.opacity)
        } else if state.isSearching {
            searchBar
                .padding(.horizontal, Self.margin)
                .padding(.vertical, 8)
                .transition(.opacity)
        } else {
            HStack(spacing: 12) {
                Text(verbatim: "Freefall")
                    .font(lettering.font(Cut(look.type.wordmark.family, .title2, .bold), points: 22))
                    .lineHeight(nil)
                    .foregroundStyle(.ink)
                    .fixedSize()
                Spacer(minLength: 0)
                if !state.rows.isEmpty {
                    Button { actions.choose(.begin(nil)) } label: {
                        Text(localized("Seç"))
                            .chat(.rowLine)
                            .fontWeight(.medium)
                            .foregroundStyle(.ink)
                            .fixedSize()
                            .padding(.horizontal, 16)
                            .frame(minHeight: 44)
                            .contentShape(.capsule)
                            .surface(.control, in: .capsule)
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint(localized("Birden çok sohbeti birlikte silmek için"))
                }
                Button {
                    actions.search("")
                    isSearchFocused.wrappedValue = true
                } label: {
                    Sign(.search)
                        .font(.system(size: 18, weight: .medium))
                        .lineHeight(nil)
                        .dynamicTypeSize(.large)
                        .foregroundStyle(.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(.circle)
                        .surface(.control, in: .circle)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(localized("Ara"))
            }
            .padding(.horizontal, Self.margin)
            .padding(.vertical, 6)
            .frame(minHeight: 56)
            .transition(.opacity)
        }
    }

    /// What he has marked so far, and the two ways on beside "Sil" at the foot: all of them, or none after all.
    private func choosingBar(_ count: Int) -> some View {
        HStack(spacing: 12) {
            Button { actions.choose(.end) } label: { headerWord(localized("Vazgeç"), at: .leading) }.buttonStyle(.plain)
            Spacer(minLength: 0)
            Text(count == 0 ? localized("Sohbet seç") : localized("\(count) sohbet"))
                .chat(.groupName)
                .foregroundStyle(.ink)
                .lineLimit(1)
                .contentTransition(.numericText())
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            Button { actions.choose(state.hasChosenAll ? .none : .all) } label: { headerWord(state.hasChosenAll ? localized("Hiçbiri") : localized("Tümü"), at: .trailing) }
                .buttonStyle(.plain)
                .accessibilityLabel(state.hasChosenAll ? localized("Seçimi kaldır") : localized("Tümünü seç"))
        }
    }

    /// Both take the same room, so that what stands between them is in the middle of the page.
    private func headerWord(_ word: String, at edge: Alignment) -> some View {
        Text(word)
            .chat(.rowLine)
            .fontWeight(.medium)
            .foregroundStyle(.signalText)
            .fixedSize()
            .frame(minWidth: 64, minHeight: 44, alignment: edge)
            .contentShape(.rect)
    }

    private var searchBar: some View {
        let query = Binding(
            get: { state.search ?? "" },
            set: { actions.search($0) }
        )
        return HStack(spacing: 10) {
            HStack(spacing: 8) {
                Sign(.search)
                    .font(.system(size: 15 * min(scale, 1.3), weight: .medium))
                    .lineHeight(nil)
                    .foregroundStyle(.soft)
                TextField(
                    localized("Sohbet ara"),
                    text: query,
                    prompt: Text(localized("Sohbet ara")).foregroundStyle(.soft)
                )
                .textFieldStyle(.plain)
                .chat(.field)
                .foregroundStyle(.ink)
                .focused(isSearchFocused)
                #if os(iOS)
                .submitLabel(.search)
                #endif
                if !(state.search ?? "").isEmpty {
                    Button { actions.search("") } label: {
                        Sign(.close)
                            .font(.system(size: 13 * min(scale, 1.3), weight: .semibold))
                            .lineHeight(nil)
                            .foregroundStyle(.soft)
                            .frame(width: 28, height: 28)
                            .contentShape(.circle)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(localized("Temizle"))
                }
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 44)
            .surface(.field, in: .capsule)

            Button {
                isSearchFocused.wrappedValue = false
                actions.search(nil)
            } label: {
                Text(localized("Vazgeç"))
                    .chat(.rowLine)
                    .fontWeight(.medium)
                    .foregroundStyle(.signalText)
                    .fixedSize()
                    .frame(minHeight: 44)
            }
            .buttonStyle(.plain)
        }
    }

    @ViewBuilder
    private var content: some View {
        if state.hasQuery {
            searchContent
        } else if state.isEmpty {
            emptyContent
        } else {
            normalContent
        }
    }

    @ViewBuilder
    private var searchContent: some View {
        let matches = state.searchResults()
        if matches.isEmpty {
            Text(localized("Böyle bir sohbet yok."))
                .chat(.rowTitle)
                .foregroundStyle(.soft)
                .padding(.horizontal, Self.margin)
                .padding(.top, 24)
        } else {
            ForEach(matches) { row in
                VStack(spacing: 0) {
                    if row.id != matches.first?.id { rowDivider }
                    ChatListRow(
                        row: row,
                        placement: .standalone,
                        badgeGroup: state.group(of: row),
                        groups: state.groups,
                        now: state.now,
                        isChosen: state.chosen.map { $0.contains(row.id) },
                        actions: actions
                    )
                }
                .id("search:\(row.id.uuidString)")
            }
        }
    }

    private var emptyContent: some View {
        VStack(alignment: .leading, spacing: 24) {
            VStack(alignment: .leading, spacing: 6) {
                Text(localized("Henüz bir sohbetin yok"))
                    .chat(.groupName)
                    .foregroundStyle(.ink)
                Text(localized("Aşağıdan yenisini başlat ya da şunlardan birini dene."))
                    .chat(.rowLine)
                    .foregroundStyle(.soft)
            }
            Ideas(style: look.surface == .solid ? .lines : .cards, ask: actions.ask)
        }
        .padding(.horizontal, Self.margin)
        .padding(.top, 20)
    }

    @ViewBuilder
    private var normalContent: some View {
        let active = state.underWay
        if !active.isEmpty {
            sectionTitle(localized("Sürüyor"))
            ForEach(active) { row in
                VStack(spacing: 0) {
                    if row.id != active.first?.id { rowDivider }
                    ChatListRow(
                        row: row,
                        placement: .standalone,
                        badgeGroup: state.group(of: row),
                        groups: state.groups,
                        now: state.now,
                        isChosen: state.chosen.map { $0.contains(row.id) },
                        actions: actions
                    )
                }
                .id("active:\(row.id.uuidString)")
            }
        }

        if !state.groups.isEmpty {
            if !active.isEmpty {
                Spacer().frame(height: 10)
            }
            ForEach(state.groups) { group in
                let members = state.rows(in: group.id)
                ChatGroupRow(
                    group: group,
                    count: state.count(of: group.id),
                    standing: state.standing(of: group.id),
                    actions: actions
                )
                .id("group:\(group.id.uuidString)")
                if group.isOpen {
                    ForEach(Array(members.enumerated()), id: \.element.id) { index, row in
                        let position: ChatRowPlacement.TreePosition = index == members.count - 1 ? .last : .middle
                        ChatListRow(
                            row: row,
                            placement: .grouped(position),
                            badgeGroup: nil,
                            groups: state.groups,
                            now: state.now,
                            isChosen: state.chosen.map { $0.contains(row.id) },
                            actions: actions
                        )
                        .id("grouped:\(group.id.uuidString):\(row.id.uuidString)")
                    }
                }
            }
        }

        let sections = state.daySections(in: calendar)
        ForEach(sections) { section in
            sectionTitle(section.title)
            ForEach(section.rows) { row in
                VStack(spacing: 0) {
                    if row.id != section.rows.first?.id { rowDivider }
                    ChatListRow(
                        row: row,
                        placement: .standalone,
                        badgeGroup: nil,
                        groups: state.groups,
                        now: state.now,
                        isChosen: state.chosen.map { $0.contains(row.id) },
                        actions: actions
                    )
                }
                .id("day:\(row.id.uuidString)")
            }
        }

        let older = state.olderRows(in: calendar)
        if !older.isEmpty {
            olderFold(count: older.count)
            if state.isOlderOpen {
                ForEach(older) { row in
                    VStack(spacing: 0) {
                        if row.id != older.first?.id { rowDivider }
                        ChatListRow(
                            row: row,
                            placement: .standalone,
                            badgeGroup: nil,
                            groups: state.groups,
                            now: state.now,
                            isChosen: state.chosen.map { $0.contains(row.id) },
                            actions: actions
                        )
                    }
                    .id("older:\(row.id.uuidString)")
                }
            }
        }
    }

    private func sectionTitle(_ title: String) -> some View {
        Text(title)
            .chat(.heading)
            .foregroundStyle(.soft)
            .accessibilityAddTraits(.isHeader)
            .padding(.horizontal, Self.margin)
            .padding(.top, 16)
            .padding(.bottom, 4)
    }

    private func olderFold(count: Int) -> some View {
        Button {
            withAnimation(look.motion.quick) { actions.toggleOlder() }
        } label: {
            HStack(spacing: 8) {
                Text(ChatListState.DayBucket.older.title)
                    .chat(.heading)
                    .foregroundStyle(.soft)
                Spacer(minLength: 0)
                Text("\(count)")
                    .chat(.rowTime)
                    .monospacedDigit()
                    .foregroundStyle(.soft)
                Sign(state.isOlderOpen ? .unfold : .forward)
                    .font(.system(size: 11 * scale, weight: .semibold))
                    .lineHeight(nil)
                    .foregroundStyle(.soft)
            }
            .padding(.horizontal, Self.margin)
            .frame(maxWidth: .infinity, minHeight: 44)
        }
        .buttonStyle(RowStyle())
        .padding(.top, 12)
        .accessibilityValue(state.isOlderOpen ? localized("Açık") : localized("Kapalı"))
    }

    private var rowDivider: some View {
        Rectangle()
            .fill(.line)
            .frame(height: hair)
            .padding(.leading, Self.margin)
            .accessibilityHidden(true)
    }
}

private struct ChatListSwipes: ViewModifier {
    #if os(iOS)
    func body(content: Content) -> some View { content.swipeActionsContainer() }
    #else
    func body(content: Content) -> some View { content }
    #endif
}
