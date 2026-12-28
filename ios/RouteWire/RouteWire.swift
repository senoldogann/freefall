import Foundation

/// What the app and its tunnel (`ios/Route`) tell each other.
enum RouteWire {
    static let bundle = "dev.freefall.app.route"
    /// Sent through iOS whenever `State` has changed. It carries nothing.
    static let changed = "dev.freefall.route.changed"
    /// The diagnostic has changed. Reading it does not check or retry the way in.
    static let diagnosticsChanged = "dev.freefall.route.diagnosticsChanged"

    enum Wish: Codable, Sendable {
        case state
        case diagnostics
        /// Asks for a page on which the owner lets this phone into his private network.
        case login
        /// What this phone lets a Mac in with (`mac/src/remote.rs`).
        case introduce(Data)
        /// Offers the phone to pair with itself: it stands in Settings under Developer Mode for some minutes, until the owner has agreed.
        case invite
        /// Looks at once whether Apple's developer image is there, and fetches it if not.
        case image
        /// One thing the Mac wants done, as it wrote it (`mac/src/bridge.rs`). The answer is that of the engine.
        case work(String)
        /// Lets the Mac have the screen reader, which serves one at a time.
        case rest
        /// What became of the way since the last time (`ios/Route/Diary.swift`).
        case diary
    }

    /// The engine's safe diagnostic for an opening that failed.
    struct Failure: Codable, Equatable, Sendable {
        enum Stage: String, CaseIterable, Codable, Sendable {
            case engine
            case tunnelInterface = "tunnel_interface"
            case firstTCP = "first_tcp"
            case pairingCheck = "pairing_check"
            case listener
            case secondTCP = "second_tcp"
            case tls
            case serviceDirectory = "service_directory"
            case service
        }

        enum PortSource: String, Codable, Sendable {
            case notSelected = "not_selected"
            case bonjour
            case lastGood = "last_good"
            case usual, explicit
            case listenerReply = "listener_reply"
            case tunnelReply = "tunnel_reply"
            case serviceDirectory = "service_directory"
        }

        let stage: Stage
        let ms: UInt64
        let port: UInt16?
        let portSource: PortSource
        let service: String?
        let error: String

        private enum CodingKeys: String, CodingKey {
            case stage, ms, port, service, error
            case portSource = "port_source"
        }

        var logLine: String {
            let service = service.map { " service=\($0)" } ?? ""
            return "step=\(stage.rawValue) ms=\(ms) port=\(port.map(String.init) ?? "none") port_source=\(portSource.rawValue)\(service) error=\(error)"
        }

        func sameCause(as other: Self) -> Bool {
            stage == other.stage && port == other.port && portSource == other.portSource && service == other.service && error == other.error
        }
    }

    /// The phone offers to pair with itself, for which the owner agrees in Settings.
    enum Invitation: Codable, Equatable, Sendable {
        /// It stands there under this name.
        case waiting(name: String)
        case failed(Refusal)

        enum Refusal: Codable, Sendable {
            case late, noWiFi, refused
        }
    }

    /// How it stands with Apple's developer image, without which nobody can read or press.
    enum Image: Codable, Equatable, Sendable {
        case ready, loading
        /// It is missing, and its 20 MB are not fetched on mobile data.
        case needsWiFi
        /// Why it did not come the last time, as the engine says it.
        case failed(String)
    }

    struct State: Codable, Equatable, Sendable {
        /// Whether the way into this phone is open.
        var hasWay = false
        var routeFailures: [Failure]?

        var routeFailure: Failure? {
            guard let routeFailures else { return nil }
            for stage in Failure.Stage.allCases.reversed() {
                if let failure = routeFailures.first(where: { $0.stage == stage }) { return failure }
            }
            return nil
        }
        /// Whether it knows what to go in with.
        var isIntroduced = false
        /// Whether the phone let itself in, and no Mac had to.
        /// Nil from a tunnel that still runs from before the update of the app.
        var isPairedWithItself: Bool?
        var invitation: Invitation?
        /// Nil until somebody has looked, which needs an open way.
        var image: Image?
        /// This phone in the owner's private network. Nil until he has let it in.
        var address: String?
        /// Where iOS last let the tunnel in. The Mac cannot ask for it from outside.
        var port: UInt16?
        var login: URL?
        /// Why the private network cannot be joined.
        var problem: String?
        /// Mobile data is the only network, where iOS opens no new way.
        var isShutOut = false
    }
}
