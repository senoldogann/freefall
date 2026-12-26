import Foundation
import Looks

/// What the owner has put away on the first page, and when.
struct PutAway: Equatable, RawRepresentable {
    private(set) var since: [String: Date]

    /// Whether the Mac is there changes many times a day, and whoever asks for something hears of it anyway.
    private static let timeToRest: TimeInterval = 24 * 3600

    init(since: [String: Date]) { self.since = since }

    init?(rawValue: String) {
        guard let since = try? JSONDecoder().decode([String: Date].self, from: Data(rawValue.utf8)) else { return nil }
        self.since = since
    }

    /// In the same order each time: Swift takes two of these for equal when this is.
    var rawValue: String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        return (try? encoder.encode(since)).map { String(decoding: $0, as: UTF8.self) } ?? "{}"
    }

    func hides(_ notice: Notice, at date: Date) -> Bool {
        guard notice.canBePutAway, let since = since[Self.key(notice)] else { return false }
        // a warning comes in other words when it becomes more urgent, and those have not been put away
        if case .warning = notice { return true }
        return date.timeIntervalSince(since) < Self.timeToRest
    }

    /// Without the warnings that are not `shown` any more: they do not come back in the same words.
    func with(_ notice: Notice, at date: Date, shown: [Notice]) -> Self {
        let kept = Set((shown + [.noMac, .afar]).map(Self.key))
        return Self(since: since.filter { kept.contains($0.key) }.merging([Self.key(notice): date]) { $1 })
    }

    private static func key(_ notice: Notice) -> String {
        switch notice {
        case .noMac: "noMac"
        case .afar: "afar"
        case let .warning(text): "warning:\(text)"
        case .fullTrust: "fullTrust"
        }
    }
}
