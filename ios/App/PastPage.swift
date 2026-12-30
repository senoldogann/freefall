import Looks
import SwiftUI

/// Fills the page "Geçmiş" of the package with what was asked, and asks for it again.
struct PastPage: View {
    let assistant: Assistant
    /// The first page is where the answer comes.
    let close: () -> Void
    @State private var search = ""
    @State private var opened: PastRequest.ID?
    /// The one whose steps are looked at.
    @State private var drawn: PastRequest?

    var body: some View {
        let entries = assistant.past.map { turn in
            PastRequest(id: turn.id, request: turn.request, result: turn.answer ?? turn.result, hasWorked: turn.hasWorked, date: turn.date, asker: turn.asker, steps: assistant.trails.of(turn: turn.id)?.steps.count ?? 0)
        }
        TimelineView(.everyMinute) { timeline in
            Searchable(isEmpty: entries.isEmpty, search: $search, prompt: localized("Geçmişte ara")) {
                PastScreen(state: PastState(entries: entries, search: search, opened: opened, now: timeline.date, isBusy: assistant.phase.isBusy), actions: actions)
            }
        }
        .fullScreenCover(item: $drawn) { entry in StepsPage(assistant: assistant, turn: entry.id) { drawn = nil } }
    }

    private var actions: PastActions {
        PastActions(
            toggle: { opened = opened == $0.id ? nil : $0.id },
            again: { entry in
                close()
                assistant.ask(entry.request)
            },
            copy: { Clipboard.lend(Markdown.plain($0.result)) },
            remove: { entry in withAnimation { assistant.removePast(entry.id) } },
            steps: { drawn = $0 }
        )
    }
}
