import Foundation

public struct AttachmentTray: Equatable, Sendable {
    public enum Item: Equatable, Sendable {
        case photo(Data)
        case file(String)
    }

    public enum Mode: Sendable { case ready, choosing, loading }
    public enum Action: Sendable { case menu, photos, camera, file, remove(Int), cancel }

    public static let limit = 4
    public var mode = Mode.ready
    public var items: [Item]

    public init(items: [Item]) { self.items = items }

    /// Some photos, or one file or video alone.
    public var fits: Bool {
        items.count <= 1 || items.count <= Self.limit && items.allSatisfy { if case .photo = $0 { true } else { false } }
    }

    var canAdd: Bool {
        if case .file = items.first { return false }
        return mode != .loading && items.count < Self.limit
    }
}
