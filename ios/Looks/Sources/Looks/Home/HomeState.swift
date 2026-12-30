import Foundation

/// All that the main screen shows, as a plain value.
public struct HomeState: Equatable, Sendable {
    public var flight: Flight
    public var notices: [Notice]
    /// Whether iOS can still ask for something Freefall would like to do by itself.
    public var needsPermission: Bool
    /// Whether anything was asked before. As long as nothing was, the page says what one could ask.
    public var hasPast: Bool
    /// Whether the answer is being said right now.
    public var isReading: Bool
    /// Whether the answer names places that can be shown on a map.
    public var hasPlaces: Bool
    /// Whether he can go on speaking after the answer without calling again.
    public var isListeningOn: Bool
    /// Nil if nothing can be added.
    public var tray: AttachmentTray? = AttachmentTray(items: [])
    /// Of a request that takes several.
    public var steps: [JobStep]

    public init(flight: Flight, notices: [Notice], needsPermission: Bool, hasPast: Bool) {
        (steps, isReading, hasPlaces, isListeningOn) = ([], false, false, false)
        self.flight = flight
        self.notices = notices
        self.needsPermission = needsPermission
        self.hasPast = hasPast
    }
}

/// What the owner can do on the main screen.
@MainActor
public struct HomeActions {
    let talk: () -> Void
    /// He has touched the field to write into.
    let beginWriting: () -> Void
    let stop: () -> Void
    /// Yes or no to the question.
    let answer: (Bool) -> Void
    let ask: (String) -> Void
    let submit: (String) -> Void
    let attach: (AttachmentTray.Action) -> Void
    let allow: () -> Void
    let endFullTrust: () -> Void
    /// Something he has read and does not want to see any more.
    let putAway: (Notice) -> Void
    let openSettings: () -> Void
    /// Everything that was asked before.
    let openHistory: () -> Void
    let copy: (String) -> Void
    /// Says the answer again, and stops saying it.
    let readAloud: () -> Void
    let hush: () -> Void
    let showOnMap: () -> Void

    public init(
        talk: @escaping () -> Void, beginWriting: @escaping () -> Void, stop: @escaping () -> Void, answer: @escaping (Bool) -> Void, ask: @escaping (String) -> Void,
        submit: @escaping (String) -> Void, attach: @escaping (AttachmentTray.Action) -> Void,
        allow: @escaping () -> Void, endFullTrust: @escaping () -> Void, putAway: @escaping (Notice) -> Void, openSettings: @escaping () -> Void,
        openHistory: @escaping () -> Void, copy: @escaping (String) -> Void, readAloud: @escaping () -> Void, hush: @escaping () -> Void,
        showOnMap: @escaping () -> Void
    ) {
        self.talk = talk
        self.beginWriting = beginWriting
        self.stop = stop
        self.answer = answer
        self.ask = ask
        self.submit = submit
        self.attach = attach
        self.allow = allow
        self.endFullTrust = endFullTrust
        self.putAway = putAway
        self.openSettings = openSettings
        self.openHistory = openHistory
        self.copy = copy
        self.readAloud = readAloud
        self.hush = hush
        self.showOnMap = showOnMap
    }

    /// For a picture, which nobody can press.
    public static let none = HomeActions(
        talk: {}, beginWriting: {}, stop: {}, answer: { _ in }, ask: { _ in }, submit: { _ in }, attach: { _ in }, allow: {}, endFullTrust: {}, putAway: { _ in }, openSettings: {}, openHistory: {}, copy: { _ in }, readAloud: {}, hush: {},
        showOnMap: {}
    )
}
