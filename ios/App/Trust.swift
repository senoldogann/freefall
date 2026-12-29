import Foundation
import Looks

/// How much the owner lets Freefall do without asking him. Only he changes it, here on the phone.
struct Trust: Codable, Equatable {
    var mode: TrustMode
    /// When full trust ends by itself. Nil: when the owner ends it.
    var until: Date?
    /// Whether a request said to the locked phone may open it. Nil, as before there was a choice, is no.
    var opensWhenAsked: Bool?

    static let usual = Trust(mode: .smart, until: nil, opensWhenAsked: false)

    /// The same with another mode.
    func with(_ mode: TrustMode, until end: Date?) -> Trust { Trust(mode: mode, until: end, opensWhenAsked: opensWhenAsked) }

    /// What counts right now: full trust that has run out is the usual one again.
    func current(at date: Date) -> Trust {
        guard mode == .full, let until, until <= date else { return self }
        return with(.smart, until: nil)
    }

    // MARK: keeping it

    private static let key = "trust"

    static func load() -> Trust {
        guard let data = UserDefaults.standard.data(forKey: key), let trust = try? JSONDecoder().decode(Trust.self, from: data) else { return .usual }
        return trust.current(at: .now)
    }

    func save() {
        guard let data = try? JSONEncoder().encode(self) else { return }
        UserDefaults.standard.set(data, forKey: Self.key)
    }
}

/// As the Mac reads it: times are the clock on the wall.
struct WireSettings: Encodable {
    let mode: TrustMode
    let until: String?
    let opensWhenAsked: Bool
    /// The Mac is to stay out of the phone (`Alone`).
    let worksAlone: Bool
    /// He wants to see on the phone where something is pressed.
    let showsTouches: Bool

    private enum CodingKeys: String, CodingKey {
        case mode, until
        case opensWhenAsked = "opens_when_asked"
        case worksAlone = "works_alone"
        case showsTouches = "shows_touches"
    }

    init(_ trust: Trust, worksAlone: Bool, showsTouches: Bool) {
        self.worksAlone = worksAlone
        self.showsTouches = showsTouches
        mode = trust.mode
        opensWhenAsked = trust.opensWhenAsked ?? false
        until = trust.until.map(Self.local)
    }

    /// What the clock of this phone shows then.
    static func local(_ date: Date) -> String {
        date.formatted(.verbatim("\(year: .padded(4))-\(month: .twoDigits)-\(day: .twoDigits)T\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits):\(second: .twoDigits)", timeZone: .current, calendar: Calendar(identifier: .gregorian)))
    }
}
