import Foundation

/// What the app and its tunnel (`ios/Route`) tell each other.
enum RouteWire {
    static let bundle = "dev.freefall.app.route"
    /// Sent through iOS whenever `State` has changed. It carries nothing.
    static let changed = "dev.freefall.route.changed"

    enum Wish: Codable, Sendable {
        case state
        /// Asks for a page on which the owner lets this phone into his private network.
        case login
        /// What this phone lets a Mac in with (`mac/src/remote.rs`).
        case introduce(Data)
        /// One thing the Mac wants done, as it wrote it (`mac/src/bridge.rs`). The answer is that of the engine.
        case work(String)
        /// Lets the Mac have the screen reader, which serves one at a time.
        case rest
        /// What became of the way since the last time (`ios/Route/Diary.swift`).
        case diary
    }

    struct State: Codable, Equatable, Sendable {
        /// Whether the way into this phone is open.
        var hasWay = false
        /// Whether it knows what to go in with.
        var isIntroduced = false
        /// This phone in the owner's private network. Nil until he has let it in.
        var address: String?
        var login: URL?
        /// Why the private network cannot be joined.
        var problem: String?
        /// Mobile data is the only network, where iOS opens no new way.
        var isShutOut = false
    }
}
