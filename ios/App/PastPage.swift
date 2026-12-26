import Looks
import SwiftUI

/// Fills the page "Geçmiş" of the package with what was asked, and asks for it again.
struct PastPage: View {
    let assistant: Assistant
    /// The first page is where the answer comes.
    let close: () -> Void
    @State private var search = ""
    @State private var opened: PastRequest.ID?

    var body: some View {
        let entries = assistant.past.map { PastRequest(id: $0.id, request: $0.request, result: $0.answer ?? $0.result, hasWorked: $0.hasWorked, date: $0.date) }
        TimelineView(.everyMinute) { timeline in
            Searchable(isEmpty: entries.isEmpty, search: $search, prompt: "Geçmişte ara") {
                PastScreen(state: PastState(entries: entries, search: search, opened: opened, now: timeline.date, isBusy: assistant.phase.isBusy), actions: actions)
            }
        }
    }

    private var actions: PastActions {
        PastActions(
            toggle: { opened = opened == $0.id ? nil : $0.id },
            again: { entry in
                close()
                assistant.ask(entry.request)
            },
            copy: { UIPasteboard.general.string = $0.result },
            remove: { entry in withAnimation { assistant.removePast(entry.id) } }
        )
    }
}

/// The page as it lies over the first one.
struct PastSheet: View {
    let assistant: Assistant
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            PastPage(assistant: assistant) { dismiss() }
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) { CloseButton { dismiss() } }
                }
        }
    }
}
