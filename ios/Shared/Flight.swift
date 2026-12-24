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
    }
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
