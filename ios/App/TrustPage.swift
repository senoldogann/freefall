import Looks
import Reflex
import SwiftUI

/// Fills the page "Ne kadar sorayım?" of the package: how much Freefall may do without asking. Full trust needs the
/// owner's face, and it ends by itself unless he says otherwise.
struct TrustPage: View {
    let assistant: Assistant
    @State private var span = TrustSpan.halfHour
    @State private var problem: String?

    var body: some View {
        // full trust ends by the clock
        TimelineView(.everyMinute) { timeline in
            TrustScreen(state: TrustState(assistant.trust.current(at: timeline.date)), span: $span, isOffering: false, actions: actions)
        }
        .navigationDestination(for: TrustPlace.self) { place in
            switch place {
            case .table: TrustTableScreen(mode: assistant.trust.current(at: .now).mode)
            }
        }
        .alert(localized("Bu izin verilmedi"), isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button(localized("Tamam")) { problem = nil }
        } message: { Text($0) }
    }

    private var actions: TrustActions {
        TrustActions(
            choose: choose,
            giveFullTrust: { choose(.full) },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            letOpen: letOpen
        )
    }

    private func choose(_ mode: TrustMode) {
        guard mode == .full else { return assistant.trust = assistant.trust.with(mode, until: nil) }
        Task {
            guard await isOwner(why: localized("Sormadan iş yapmama izin vermek için")) else { return }
            assistant.trust = assistant.trust.with(.full, until: span.end(from: .now, in: .current))
        }
    }

    private func letOpen(_ mayOpen: Bool) {
        Task {
            if mayOpen { guard await isOwner(why: localized("Kilitli telefonu açmama izin vermek için")) else { return } }
            assistant.trust.opensWhenAsked = mayOpen
        }
    }

    private func isOwner(why: String) async -> Bool {
        do {
            return try await OwnerFace.isHere(why: why)
        } catch {
            problem = localized("Seni Face ID ile tanıyamadım.")
            return false
        }
    }
}

private extension TrustSpan {
    func end(from date: Date, in calendar: Calendar) -> Date? {
        switch self {
        case .halfHour: date.addingTimeInterval(30 * 60)
        case .today: calendar.dateInterval(of: .day, for: date)?.end
        case .open: nil
        }
    }
}

private extension TrustState {
    init(_ trust: Trust) {
        self.init(mode: trust.mode, end: trust.until.map(Trust.time), opensWhenAsked: trust.opensWhenAsked == true)
    }
}

extension Trust {
    /// "14.30", as everywhere in the app.
    fileprivate static func time(_ date: Date) -> String { Days(calendar: .current).time(date) }

    /// "14.30'a kadar" without the case ending, which would have to follow the sound of the number.
    var end: String { until.map { localized("bitiş \(Self.time($0))") } ?? localized("sen bitirene kadar") }
}
