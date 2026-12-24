import Foundation

/// How much the owner lets Freefall do without asking him. Only he changes it, here on the phone.
struct Trust: Codable, Equatable {
    enum Mode: String, Codable, CaseIterable, Identifiable {
        case ask, smart, full

        var id: Self { self }
    }

    var mode: Mode
    /// When full trust ends by itself. Nil: when the owner ends it.
    var until: Date?

    static let usual = Trust(mode: .smart, until: nil)

    /// What counts right now: full trust that has run out is the usual one again.
    func current(at date: Date) -> Trust {
        guard mode == .full, let until, until <= date else { return self }
        return .usual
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
    let mode: Trust.Mode
    let until: String?

    init(_ trust: Trust) {
        mode = trust.mode
        until = trust.until?.formatted(.verbatim("\(year: .padded(4))-\(month: .twoDigits)-\(day: .twoDigits)T\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits):\(second: .twoDigits)", timeZone: .current, calendar: Calendar(identifier: .gregorian)))
    }
}
