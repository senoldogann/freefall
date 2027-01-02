import Foundation

/// All that the list of chats shows, as a plain value.
public struct ChatListState: Equatable, Sendable {
    public enum DayBucket: Hashable, Sendable {
        case today, yesterday, lastWeek, older

        public var title: String {
            switch self {
            case .today: localized("Bugün")
            case .yesterday: localized("Dün")
            case .lastWeek: localized("Son 7 gün")
            case .older: localized("Daha eski")
            }
        }
    }

    public struct DaySection: Identifiable, Equatable, Sendable {
        public let bucket: DayBucket
        public let rows: [ChatRow]

        public var id: DayBucket { bucket }
        public var title: String { bucket.title }

        public init(bucket: DayBucket, rows: [ChatRow]) {
            self.bucket = bucket
            self.rows = rows
        }
    }

    /// What a closed group shows on its header when something inside it is still running.
    public enum GroupStanding: Equatable, Sendable {
        case quiet
        case working
        case asking
    }

    public var rows: [ChatRow]
    public var groups: [ChatGroup]
    public var notices: [Notice]
    /// Whether iOS has not asked yet for all that the phone can do by itself.
    public var needsPermission: Bool
    /// Nil while search is closed; empty string while the field is open and blank.
    public var search: String?
    /// Whether the "Daha eski" fold at the foot is unfolded.
    public var isOlderOpen: Bool
    /// The chats he has marked to do something with all of them. Nil while he marks none.
    public var chosen: Set<ChatRow.ID>?
    /// The moment day headings and elapsed times are measured against.
    public var now: Date

    public init(rows: [ChatRow], groups: [ChatGroup], notices: [Notice], needsPermission: Bool, search: String?, isOlderOpen: Bool, chosen: Set<ChatRow.ID>? = nil, now: Date) {
        self.rows = rows
        self.groups = groups
        self.notices = notices
        self.needsPermission = needsPermission
        self.search = search
        self.isOlderOpen = isOlderOpen
        self.chosen = chosen
        self.now = now
    }

    public var isSearching: Bool { search != nil }
    public var isChoosing: Bool { chosen != nil }
    /// What "all" means: whatever the search has found, or every chat, also those in a closed group and behind the fold.
    public var choosable: Set<ChatRow.ID> { Set((hasQuery ? searchResults() : rows).map(\.id)) }
    public var hasChosenAll: Bool { chosen?.isSuperset(of: choosable) == true }
    public var hasQuery: Bool { !Finding.words(of: search ?? "").isEmpty }
    public var isEmpty: Bool { rows.isEmpty && groups.isEmpty }

    /// Whether any chat is waiting for the owner's answer.
    public var hasWaiting: Bool {
        rows.contains {
            if case .asking = $0.standing { true } else { false }
        }
    }

    /// Everything under way, from any group or none, with those waiting for the owner first.
    public var underWay: [ChatRow] {
        rows.filter(\.standing.isUnderWay).sorted(by: Self.ordered)
    }

    /// Finished chats belonging to one group, newest first. Under-way chats stand only in "Sürüyor".
    public func rows(in groupID: ChatGroup.ID) -> [ChatRow] {
        rows.filter { $0.group == groupID && !$0.standing.isUnderWay }.sorted(by: Self.newestFirst)
    }

    /// How many chats belong to one group in total, including any currently under way in "Sürüyor".
    public func count(of groupID: ChatGroup.ID) -> Int {
        rows.filter { $0.group == groupID }.count
    }

    /// The group a chat belongs to, if any.
    public func group(of row: ChatRow) -> ChatGroup? {
        guard let id = row.group else { return nil }
        return groups.first { $0.id == id }
    }

    public func standing(of groupID: ChatGroup.ID) -> GroupStanding {
        let members = rows.filter { $0.group == groupID }
        if members.contains(where: { if case .asking = $0.standing { true } else { false } }) { return .asking }
        if members.contains(where: \.standing.isUnderWay) { return .working }
        return .quiet
    }

    /// Ungrouped finished chats in "Bugün", "Dün", "Son 7 gün", newest first inside each bucket.
    public func daySections(in calendar: Calendar) -> [DaySection] {
        let loose = ungroupedFinished
        return [DayBucket.today, .yesterday, .lastWeek].compactMap { bucket in
            let matching = loose.filter { Self.bucket(of: $0.at, now: now, in: calendar) == bucket }.sorted(by: Self.newestFirst)
            return matching.isEmpty ? nil : DaySection(bucket: bucket, rows: matching)
        }
    }

    /// Ungrouped finished chats older than seven days, behind the "Daha eski" fold.
    public func olderRows(in calendar: Calendar) -> [ChatRow] {
        ungroupedFinished.filter { Self.bucket(of: $0.at, now: now, in: calendar) == .older }.sorted(by: Self.newestFirst)
    }

    /// Chats whose title or line matches every word of the search, without regard to case or Turkish letters.
    public func searchResults() -> [ChatRow] {
        let words = Finding.words(of: search ?? "")
        guard !words.isEmpty else { return [] }
        return rows.filter { row in
            let haystack = Finding.plain("\(row.title) \(row.line)")
            return words.allSatisfy(haystack.contains)
        }.sorted(by: Self.ordered)
    }

    private var ungroupedFinished: [ChatRow] {
        let knownGroups = Set(groups.map(\.id))
        return rows.filter { row in
            guard !row.standing.isUnderWay else { return false }
            guard let group = row.group else { return true }
            return !knownGroups.contains(group)
        }
    }

    /// Distance in calendar days from `date` to `now`: 0 today, 1 yesterday, 2...7 last 7 days, > 7 older.
    public static func bucket(of date: Date, now: Date, in calendar: Calendar) -> DayBucket {
        let distance = calendar.dateComponents([.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)).day ?? 0
        if distance <= 0 { return .today }
        if distance == 1 { return .yesterday }
        if distance <= 7 { return .lastWeek }
        return .older
    }

    /// Short time or date at the trailing edge of a finished chat row.
    public static func rowTime(of date: Date, now: Date, in calendar: Calendar) -> String {
        switch bucket(of: date, now: now, in: calendar) {
        case .today:
            return clockTime(of: date, in: calendar)
        case .yesterday:
            return localized("Dün")
        case .lastWeek, .older:
            let sameYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
            if Language.now == .turkish {
                let pattern: Date.FormatString = sameYear ? "\(day: .defaultDigits) \(month: .abbreviated)" : "\(day: .defaultDigits) \(month: .abbreviated) \(year: .padded(4))"
                return date.formatted(.verbatim(pattern, locale: Language.turkish.locale, timeZone: calendar.timeZone, calendar: calendar))
            }
            let style = Date.FormatStyle(locale: Language.now.locale, calendar: calendar, timeZone: calendar.timeZone)
            return date.formatted(sameYear ? style.month(.abbreviated).day() : style.month(.abbreviated).day().year())
        }
    }

    /// "09.38" in Turkish, "9:38 AM" in English.
    static func clockTime(of date: Date, in calendar: Calendar) -> String {
        if Language.now == .turkish {
            let clock: Date.FormatString = "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)).\(minute: .twoDigits)"
            return date.formatted(.verbatim(clock, locale: Language.turkish.locale, timeZone: calendar.timeZone, calendar: calendar))
        }
        return date.formatted(Date.FormatStyle(locale: Language.now.locale, calendar: calendar, timeZone: calendar.timeZone).hour().minute())
    }

    private static func priority(of standing: ChatStanding) -> Int {
        switch standing {
        case .asking: 0
        case .usingPhone: 1
        case .working: 2
        case .waitingForPhone: 3
        case .failed, .done, .new: 4
        }
    }

    private static func ordered(_ one: ChatRow, _ other: ChatRow) -> Bool {
        let left = priority(of: one.standing)
        let right = priority(of: other.standing)
        if left != right { return left < right }
        return newestFirst(one, other)
    }

    private static func newestFirst(_ one: ChatRow, _ other: ChatRow) -> Bool {
        if one.at != other.at { return one.at > other.at }
        return one.id.uuidString < other.id.uuidString
    }
}

/// How he marks several chats.
public enum ChoosingChats: Equatable, Sendable {
    /// With this one marked already.
    case begin(ChatRow.ID?)
    case toggle(ChatRow.ID)
    case all, none
    case end
    /// He has said yes to that.
    case delete
}

/// What the owner can do on the list of chats.
@MainActor
public struct ChatListActions {
    public let open: (ChatRow) -> Void
    public let delete: (ChatRow) -> Void
    public let choose: (ChoosingChats) -> Void
    public let renameChat: (ChatRow) -> Void
    /// Nil moves the chat out of its group.
    public let moveChat: (ChatRow, ChatGroup.ID?) -> Void
    public let toggleGroup: (ChatGroup.ID) -> Void
    public let renameGroup: (ChatGroup) -> Void
    public let editGroup: (ChatGroup) -> Void
    public let ungroup: (ChatGroup) -> Void
    /// Starts creating a group, optionally moving a chat into it right away.
    public let newGroup: (ChatRow?) -> Void
    public let toggleOlder: () -> Void
    public let search: (String?) -> Void
    /// Tapping a suggested sentence when there are no chats yet.
    public let ask: (String) -> Void
    public let endFullTrust: () -> Void
    public let putAway: (Notice) -> Void
    /// iOS asks for what it has not asked for yet.
    public let allow: () -> Void

    public init(
        open: @escaping (ChatRow) -> Void,
        delete: @escaping (ChatRow) -> Void,
        choose: @escaping (ChoosingChats) -> Void,
        renameChat: @escaping (ChatRow) -> Void,
        moveChat: @escaping (ChatRow, ChatGroup.ID?) -> Void,
        toggleGroup: @escaping (ChatGroup.ID) -> Void,
        renameGroup: @escaping (ChatGroup) -> Void,
        editGroup: @escaping (ChatGroup) -> Void,
        ungroup: @escaping (ChatGroup) -> Void,
        newGroup: @escaping (ChatRow?) -> Void,
        toggleOlder: @escaping () -> Void,
        search: @escaping (String?) -> Void,
        ask: @escaping (String) -> Void,
        endFullTrust: @escaping () -> Void,
        putAway: @escaping (Notice) -> Void,
        allow: @escaping () -> Void
    ) {
        self.open = open
        self.delete = delete
        self.choose = choose
        self.renameChat = renameChat
        self.moveChat = moveChat
        self.toggleGroup = toggleGroup
        self.renameGroup = renameGroup
        self.editGroup = editGroup
        self.ungroup = ungroup
        self.newGroup = newGroup
        self.toggleOlder = toggleOlder
        self.search = search
        self.ask = ask
        self.endFullTrust = endFullTrust
        self.putAway = putAway
        self.allow = allow
    }

    /// For a picture, which nobody can press.
    public static let none = ChatListActions(
        open: { _ in }, delete: { _ in }, choose: { _ in }, renameChat: { _ in }, moveChat: { _, _ in },
        toggleGroup: { _ in }, renameGroup: { _ in }, editGroup: { _ in }, ungroup: { _ in },
        newGroup: { _ in }, toggleOlder: {}, search: { _ in }, ask: { _ in }, endFullTrust: {}, putAway: { _ in }, allow: {}
    )
}
