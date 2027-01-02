import SwiftUI

/// Counts how long a running chat has been under way without waking any parent view each second.
struct ElapsedClock: View {
    let since: Date
    let referenceNow: Date
    @Environment(\.frozenTime) private var frozenTime
    @Environment(\.isPicture) private var isPicture
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        if frozenTime != nil || isPicture || scenePhase == .background {
            label(at: referenceNow)
        } else {
            TimelineView(.periodic(from: since, by: 1)) { timeline in
                label(at: timeline.date)
            }
        }
    }

    private func label(at date: Date) -> some View {
        Text(Self.format(from: since, to: date))
            .monospacedDigit()
            .fixedSize()
    }

    /// "40 sn", "3 dk", "2 sa" in Turkish; "40s", "3m", "2h" in English.
    nonisolated static func format(from since: Date, to now: Date) -> String {
        let total = max(Int(now.timeIntervalSince(since)), 0)
        if total < 60 { return localized("\(total) sn") }
        let minutes = total / 60
        if minutes < 60 { return localized("\(minutes) dk") }
        let hours = minutes / 60
        return localized("\(hours) sa")
    }
}

/// The second line of a chat row: its sign and what it is at, or how its last answer begins.
struct ChatStandingLine: View {
    let standing: ChatStanding
    let line: String
    @Environment(\.isChatTall) private var isTall

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if let glyph = Self.glyph(for: standing) {
                Sign(glyph)
                    .chat(.rowLine)
                    .lineHeight(nil)
                    .foregroundStyle(Self.tone(for: standing))
            }
            Text(Self.text(for: standing, line: line))
                .chat(.rowLine)
                .foregroundStyle(Self.tone(for: standing))
                .lineLimit(isTall ? 2 : 1)
                .truncationMode(.tail)
        }
    }

    static func glyph(for standing: ChatStanding) -> Glyph? {
        switch standing {
        case .asking: .question
        case .usingPhone: .phone
        case let .working(doing, _): doing.glyph
        case .waitingForPhone: .clock
        case .failed: .warning
        case .done, .new: nil
        }
    }

    static func text(for standing: ChatStanding, line: String) -> String {
        let trimmed = line.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmed.isEmpty {
            return switch standing {
            case .asking: localized("Seni bekliyor: \(trimmed)")
            case .usingPhone: localized("Telefonu kullanıyor: \(trimmed)")
            default: trimmed
            }
        }
        return switch standing {
        case .asking: localized("Seni bekliyor")
        case .usingPhone: localized("Telefonu kullanıyor")
        case .working: localized("Çalışıyor")
        case .waitingForPhone: localized("Telefon için sırada")
        case .failed: localized("Tamamlanamadı")
        case .done, .new: ""
        }
    }

    static func tone(for standing: ChatStanding) -> Ink {
        switch standing {
        case .asking, .failed: .warning
        case .usingPhone, .working: .signalText
        case .waitingForPhone, .done, .new: .soft
        }
    }
}
