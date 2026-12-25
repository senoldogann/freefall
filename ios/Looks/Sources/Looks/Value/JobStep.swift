/// One step of a request that takes several, as the Mac tells about it.
public struct JobStep: Codable, Hashable, Sendable {
    public enum State: String, Codable, Hashable, Sendable, CaseIterable {
        case waiting, running, done
        /// Only the owner can go on.
        case parked
        case failed
        /// It may have worked, but nobody could see it.
        case unsure
        /// Something it needs did not work.
        case skipped

        public var isOver: Bool { self != .waiting && self != .running && self != .parked }
    }

    public let title: String
    public let state: State

    public init(title: String, state: State) {
        self.title = title
        self.state = state
    }
}
