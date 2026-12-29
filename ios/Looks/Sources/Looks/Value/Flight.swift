import Foundation

/// How far a request has come.
public enum Phase: String, Codable, Hashable, Sendable, CaseIterable {
    case idle, listening, working, asking, landed, failed

    public var title: String {
        switch self {
        case .idle: localized("Hazır")
        case .listening: localized("Dinliyorum")
        case .working: localized("Yapıyorum")
        case .asking: localized("Onayın gerekiyor")
        case .landed: localized("Bitti")
        case .failed: localized("Olmadı")
        }
    }

    public var glyph: Glyph {
        switch self {
        case .idle: .microphone
        case .listening: .wave
        case .working: .down
        case .asking: .question
        case .landed: .check
        case .failed: .exclamation
        }
    }

    public var isBusy: Bool { self == .listening || self == .working || self == .asking }
}

/// A question about a step that cannot be undone.
public struct Inquiry: Codable, Hashable, Sendable {
    public let question: String
    /// Whom or what it is about and in which app, for example "Ali, WhatsApp".
    public let place: String
    /// The text to send, or the name of the control.
    public let content: String
    /// What the button for yes says.
    public let yes: String
    /// And the one for no.
    public let no: String
    /// The entry of the vault that a yes opens. Then only his face says yes, on a page of its own.
    public var vault: String?

    /// What the button for no says unless the question calls for another word. The Mac leaves that to the phone and sends none.
    public static var goBack: String { localized("Vazgeç") }

    /// Tells it from the question before and after it. The Mac makes it the same way (`Inquiry::id`).
    public var id: String { [question, place, content].joined(separator: "\n") }

    public init(from decoder: any Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        question = try fields.decode(String.self, forKey: .question)
        place = try fields.decode(String.self, forKey: .place)
        content = try fields.decode(String.self, forKey: .content)
        yes = try fields.decode(String.self, forKey: .yes)
        no = try fields.decodeIfPresent(String.self, forKey: .no) ?? Self.goBack
        vault = try fields.decodeIfPresent(String.self, forKey: .vault)
    }

    public init(question: String, place: String, content: String, yes: String, no: String) {
        self.question = question
        self.place = place
        self.content = content
        self.yes = yes
        self.no = no
    }
}

/// One request from the first word to the result: everything a look may draw, and all it gets.
public struct Flight: Hashable, Sendable {
    public var phase: Phase
    /// How loud the owner speaks, 0...1. Fresh in every frame of the stage while listening, otherwise 0.
    public var level: Double
    /// 1 is the top of the jump, 0 the ground.
    public var altitude: Double
    /// What the owner said or typed.
    public var heard: String
    /// What is being done, or what came of it.
    public var status: String
    /// What the owner has to decide, in the phase `asking`.
    public var inquiry: Inquiry?
    /// A clock in seconds for motion of the stage that goes on. It runs only in the phases that have a `StageRate`, and never with
    /// Reduce Motion, so draw with it modulo a period of your own, and never wait for it.
    public var time: Double
    /// Whether a finger is on the stage.
    public var isPressed: Bool
    /// Whether the owner asked iOS for less motion. Springs and transitions of the look are calm by themselves then.
    public var isStill: Bool

    public init(phase: Phase, altitude: Double, heard: String, status: String, inquiry: Inquiry?) {
        self.phase = phase
        self.altitude = altitude
        self.heard = heard
        self.status = status
        self.inquiry = inquiry
        level = 0
        time = 0
        isPressed = false
        isStill = false
    }

    /// The same flight with some of it replaced.
    func with(_ change: (inout Flight) -> Void) -> Flight {
        var copy = self
        change(&copy)
        return copy
    }
}
