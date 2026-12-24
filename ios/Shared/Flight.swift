import ActivityKit
import Foundation

/// One request from the first word to the result, as the Dynamic Island and the lock screen show it.
struct FlightAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var phase: Phase
        /// What was heard, what is being done or what came out, depending on the phase.
        var text: String
        /// 1 is the top of the jump, 0 the ground.
        var altitude: Double
        /// What the owner has to decide, in the phase `asking`.
        var inquiry: Inquiry?
    }
}

/// A question about a step that cannot be undone.
struct Inquiry: Codable, Hashable, Sendable {
    let question: String
    /// Whom or what it is about and in which app, for example "Ali, WhatsApp".
    let place: String
    /// The text to send, or the name of the control.
    let content: String
    /// What the button for yes says.
    let yes: String
}

enum Phase: String, Codable, Hashable, Sendable {
    case idle, listening, working, asking, landed, failed

    var title: LocalizedStringResource {
        switch self {
        case .idle: "Hazır"
        case .listening: "Dinliyorum"
        case .working: "Yapıyorum"
        case .asking: "Onayın gerekiyor"
        case .landed: "Bitti"
        case .failed: "Olmadı"
        }
    }

    var symbol: String {
        switch self {
        case .idle: "mic.fill"
        case .listening: "waveform"
        case .working: "arrow.down"
        case .asking: "questionmark"
        case .landed: "checkmark"
        case .failed: "exclamationmark"
        }
    }

    var isBusy: Bool { self == .listening || self == .working || self == .asking }
}
