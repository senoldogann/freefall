import Foundation

/// All that the main screen shows, as a plain value.
public struct HomeState: Equatable, Sendable {
    public var flight: Flight
    public var notices: [Notice]
    /// Whether iOS can still ask for something Freefall would like to do by itself.
    public var needsPermission: Bool
    /// The latest first.
    public var past: [PastRequest]
    /// Of a request that takes several.
    public var steps: [JobStep]

    public init(flight: Flight, notices: [Notice], needsPermission: Bool, past: [PastRequest]) {
        steps = []
        self.flight = flight
        self.notices = notices
        self.needsPermission = needsPermission
        self.past = past
    }
}

/// Something that was asked, and what came of it.
public struct PastRequest: Identifiable, Equatable, Sendable {
    public let id: UUID
    public let request: String
    public let result: String
    public let hasWorked: Bool

    public init(id: UUID, request: String, result: String, hasWorked: Bool) {
        self.id = id
        self.request = request
        self.result = result
        self.hasWorked = hasWorked
    }
}

/// What the owner can do on the main screen.
@MainActor
public struct HomeActions {
    let talk: () -> Void
    let stop: () -> Void
    /// Yes or no to the question.
    let answer: (Bool) -> Void
    let ask: (String) -> Void
    let allow: () -> Void
    let endFullTrust: () -> Void
    /// Something he has read and does not want to see any more.
    let putAway: (Notice) -> Void
    let openSettings: () -> Void

    public init(
        talk: @escaping () -> Void, stop: @escaping () -> Void, answer: @escaping (Bool) -> Void, ask: @escaping (String) -> Void,
        allow: @escaping () -> Void, endFullTrust: @escaping () -> Void, putAway: @escaping (Notice) -> Void, openSettings: @escaping () -> Void
    ) {
        self.talk = talk
        self.stop = stop
        self.answer = answer
        self.ask = ask
        self.allow = allow
        self.endFullTrust = endFullTrust
        self.putAway = putAway
        self.openSettings = openSettings
    }

    /// For a picture, which nobody can press.
    public static let none = HomeActions(talk: {}, stop: {}, answer: { _ in }, ask: { _ in }, allow: {}, endFullTrust: {}, putAway: { _ in }, openSettings: {})
}
