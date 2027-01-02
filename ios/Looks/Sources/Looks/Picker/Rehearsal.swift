import Foundation

/// A made-up request that a look plays when it is chosen, so that its motion and a chat in it are seen and not only its colours.
enum Rehearsal {
    struct Moment: Equatable {
        let state: ChatState
        let flight: Flight
        let composer: ComposerState
    }

    private static let chatID = UUID(uuidString: "00000000-0000-0000-0000-000000000001") ?? UUID()
    private static let saidID = UUID(uuidString: "00000000-0000-0000-0000-000000000002") ?? UUID()
    private static let stepsID = UUID(uuidString: "00000000-0000-0000-0000-000000000003") ?? UUID()
    private static let stepID = UUID(uuidString: "00000000-0000-0000-0000-000000000004") ?? UUID()
    private static let toldID = UUID(uuidString: "00000000-0000-0000-0000-000000000005") ?? UUID()
    private static let at = Date(timeIntervalSinceReferenceDate: 0)

    private static var composer: ComposerState {
        ComposerState(thinker: .init(name: "Sonnet", effort: nil), fullTrust: nil, tray: AttachmentTray(items: []), others: .none, listensOn: false)
    }

    private static let idle = Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil)

    /// A new chat at rest: the stage of the look and "Ne yapayım?".
    static var still: Moment {
        Moment(state: ChatState(id: chatID, title: "", standing: .new, entries: []), flight: idle, composer: composer)
    }

    /// Each moment with how long it lasts: the stage moves while listening, then the chat carries out the request.
    static var moments: [(Moment, Duration)] {
        let request = localized("Yarın sabah 7'ye alarm kur")
        let title = localized("Alarm")
        let asked = ChatEntry(id: saidID, at: at, kind: .said(request, []))
        let setting = ChatStep(id: stepID, text: localized("Alarm kuruluyor"), doing: .planning, state: .running)
        let set = ChatStep(id: stepID, text: localized("Alarm kuruluyor"), doing: .planning, state: .done)
        let working = ChatState(id: chatID, title: title, standing: .working(.planning, since: at), entries: [asked, ChatEntry(id: stepsID, at: at, kind: .steps([setting]))])
        let done = ChatState(
            id: chatID, title: title, standing: .done,
            entries: [asked, ChatEntry(id: stepsID, at: at, kind: .steps([set])), ChatEntry(id: toldID, at: at, kind: .told(localized("Alarm yarın 07.00'de çalacak.")))]
        )
        return [
            (listening(localized("Yarın sabah")), .seconds(0.7)),
            (listening(request), .seconds(1.1)),
            (Moment(state: working, flight: Flight(phase: .working, altitude: 0.7, heard: request, status: setting.text, inquiry: nil), composer: composer), .seconds(1.4)),
            (Moment(state: done, flight: idle, composer: composer), .seconds(2.2)),
            (still, .zero),
        ]
    }

    /// A voice nobody hears: louder and quieter like syllables.
    static func level() -> Double {
        let time = Date.now.timeIntervalSinceReferenceDate
        return abs(sin(time * 7)) * 0.55 + abs(sin(time * 3.1)) * 0.3
    }

    private static func listening(_ heard: String) -> Moment {
        Moment(
            state: ChatState(id: chatID, title: "", standing: .new, entries: []),
            flight: Flight(phase: .listening, altitude: 1, heard: heard, status: "", inquiry: nil),
            composer: composer
        )
    }
}
