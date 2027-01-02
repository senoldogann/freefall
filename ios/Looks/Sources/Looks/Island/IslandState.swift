import Foundation

/// What the Dynamic Island and the lock screen show of a flight, as it travels to them.
public struct IslandState: Codable, Hashable, Sendable {
    public var phase: Phase
    /// What was heard, what is being done or what came out, depending on the phase.
    public var text: String
    /// 1 is the top of the jump, 0 the ground.
    public var altitude: Double
    /// What the owner has to decide, in the phase `asking`.
    public var inquiry: Inquiry?
    /// The request that has asked it. Nil if it belongs to none.
    public var asker: String?
    public var outfit: Outfit
    /// While something is being done, what that is. Nil if nobody has said.
    public var doing: Doing?

    public init(phase: Phase, text: String, altitude: Double, inquiry: Inquiry?, outfit: Outfit, doing: Doing?) {
        self.phase = phase
        self.doing = doing
        self.text = text
        self.altitude = altitude
        self.inquiry = inquiry
        self.outfit = outfit
    }

    public init(from decoder: any Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        phase = try fields.decode(Phase.self, forKey: .phase)
        text = try fields.decode(String.self, forKey: .text)
        altitude = try fields.decode(Double.self, forKey: .altitude)
        inquiry = try fields.decodeIfPresent(Inquiry.self, forKey: .inquiry)
        asker = try fields.decodeIfPresent(String.self, forKey: .asker)
        doing = try fields.decodeIfPresent(Doing.self, forKey: .doing)
        // an activity that began before an update of the app may not know of looks
        outfit = try fields.decodeIfPresent(Outfit.self, forKey: .outfit) ?? .first
    }

    /// Until when this may be believed without another word of the app: iOS may have ended it in the middle of its work. No step is silent for longer, and what waits for the
    /// owner or is over stays true.
    public func isTrueUntil(from now: Date) -> Date? {
        (phase == .listening || phase == .working) && doing != .waiting ? now + 120 : nil
    }

    /// The same once that time is over. It may have been done all the same.
    public var unknown: Self {
        Self(phase: .idle, text: localized("Ne durumda olduğunu bilmiyorum. Freefall'ı aç."), altitude: 0, inquiry: nil, outfit: outfit, doing: nil)
    }

    /// iOS plays only what lies between two messages, so nothing runs here.
    var flight: Flight { Flight(phase: phase, altitude: altitude, heard: "", status: text, inquiry: inquiry) }
}

/// What an alarm or a timer carries along for the lock screen.
public struct AlarmNote: Codable, Hashable, Sendable {
    public let isTimer: Bool
    public let outfit: Outfit

    public init(isTimer: Bool, outfit: Outfit) {
        self.isTimer = isTimer
        self.outfit = outfit
    }

    /// An alarm that was set before there were looks still has to ring.
    public init(from decoder: any Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        self.init(isTimer: try fields.decode(Bool.self, forKey: .isTimer), outfit: try fields.decodeIfPresent(Outfit.self, forKey: .outfit) ?? .first)
    }
}
