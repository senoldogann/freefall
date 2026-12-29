/// What is planned: never told by the Mac, as it was told last, or as it is now.
public enum PlanListing: Equatable, Sendable {
    case unseen, saved([ForLater]), current([ForLater])

    public var rows: [ForLater] {
        switch self {
        case .unseen: []
        case let .saved(items), let .current(items): items
        }
    }

    /// Whether one of them can be removed: only from the list as it is now, and one after the other.
    func canRemove(after removal: PlanRemovalNote?) -> Bool {
        if case .current = self { removal != .waiting } else { false }
    }

    /// Nil as long as nobody knows.
    var summary: String? {
        switch self {
        case .unseen: nil
        case let .saved(rows): rows.isEmpty ? nil : "\(rows.count)"
        case let .current(rows): rows.isEmpty ? localized("Yok") : "\(rows.count)"
        }
    }
}

/// What became of a removal, as long as the next list of the Mac has not shown it.
public enum PlanRemovalNote: Equatable, Sendable {
    case waiting, uncertain

    var text: String {
        switch self {
        case .waiting: localized("Siliniyor.")
        case .uncertain: localized("Mac'in cevap vermedi. Plan silindi mi, belli değil.")
        }
    }
}

/// A successful read with no alarms is different from iOS not returning its list.
public enum AlarmListing<Item> {
    case loading, unavailable, listed([Item])

    public init(read: () throws -> [Item]) {
        do { self = .listed(try read()) } catch { self = .unavailable }
    }

    public func map<Value>(_ transform: (Item) -> Value) -> AlarmListing<Value> {
        switch self {
        case .loading: .loading
        case .unavailable: .unavailable
        case let .listed(rows): .listed(rows.map(transform))
        }
    }

    public var rows: [Item] { if case let .listed(items) = self { items } else { [] } }

    var summary: String {
        switch self {
        case .loading: localized("Okunuyor")
        case .unavailable: localized("Okunamadı")
        case let .listed(rows): rows.isEmpty ? localized("Yok") : "\(rows.count)"
        }
    }
}

extension AlarmListing: Equatable where Item: Equatable {}
extension AlarmListing: Sendable where Item: Sendable {}
