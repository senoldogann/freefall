import Looks
import Reflex
import SwiftUI

/// Fills the page "Hafıza" of the package with what the Mac remembers about the owner, and shows the pages behind it.
struct MemoryView: View {
    let memory: Memory
    let isMacThere: Bool
    @State private var search = ""
    @State private var doomed: MemoryEntry?
    @State private var places: [SavedPlace] = []
    @State private var doomedPlace: SavedPlace?
    @State private var trouble: String?

    var body: some View {
        let state = memory.state(isMacThere: isMacThere, places: places, search: search)
        Searchable(isEmpty: state.entries.isEmpty && state.places.isEmpty, search: $search, prompt: localized("Hafızada ara")) {
            MemoryScreen(state: state, actions: memory.actions(doomed: $doomed, doomedPlace: $doomedPlace))
                .modifier(Removal(title: localized("Bu yeri unutayım mı?"), word: localized("Unut"), doomed: $doomedPlace, name: question, remove: forget))
        }
        // one may have been saved or forgotten by voice meanwhile, and iOS may only now let them be read
        .onChange(of: Assistant.shared.phase, initial: true) { places = Assistant.shared.savedPlaces }
            .modifier(Trouble(text: $trouble))
            .modifier(Removal(title: localized("Kilitlemiştin, yine de unutayım mı?"), word: localized("Unut"), doomed: $doomed, name: \.text, remove: memory.forget))
            .navigationDestination(for: MemoryPlace.self) { place in
                switch place {
                case let .entry(entry): MemoryDetail(touched: entry, memory: memory, isMacThere: isMacThere)
                case let .kind(kind): MemoryKindPage(kind: kind, memory: memory, isMacThere: isMacThere)
                case .forgetting: ForgettingPage(memory: memory, isMacThere: isMacThere)
                }
            }
    }

    private func question(_ place: SavedPlace) -> String {
        "\(place.name)\n\(Arrivals.consequence(plans: Assistant.shared.plansNeeding(place.id)))"
    }

    private func forget(_ place: SavedPlace) {
        do { try Assistant.shared.hands.arrivals.forget([place.id]) } catch { trouble = "\(error)" }
        places = Assistant.shared.savedPlaces
    }
}

/// Says why something was not forgotten.
private struct Trouble: ViewModifier {
    @Binding var text: String?

    func body(content: Content) -> some View {
        content.alert(localized("Unutamadım"), isPresented: .constant(text != nil), presenting: text) { _ in
            Button(localized("Tamam")) { text = nil }
        } message: { Text($0) }
    }
}

/// A page on its own over the first one, with a way to close it; the page is handed that way, for whoever must close
/// it from inside.
struct PageSheet<Page: View>: View {
    @ViewBuilder let page: (@escaping () -> Void) -> Page
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            page { dismiss() }
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) { CloseButton { dismiss() } }
                }
        }
    }
}

/// Where there is nothing, there is nothing to search either.
struct Searchable<Content: View>: View {
    let isEmpty: Bool
    @Binding var search: String
    let prompt: String
    @ViewBuilder let content: Content

    var body: some View {
        if isEmpty {
            content
        } else {
            content.searchable(text: $search, prompt: prompt).scrollDismissesKeyboard(.immediately)
        }
    }
}

private struct MemoryKindPage: View {
    let kind: MemoryKind
    let memory: Memory
    let isMacThere: Bool
    @State private var search = ""
    @State private var doomed: MemoryEntry?

    var body: some View {
        // a page of one kind has no places on it
        MemoryKindScreen(kind: kind, state: memory.state(isMacThere: isMacThere, places: [], search: search), actions: memory.actions(doomed: $doomed, doomedPlace: .constant(nil)))
            .modifier(Removal(title: localized("Kilitlemiştin, yine de unutayım mı?"), word: localized("Unut"), doomed: $doomed, name: \.text, remove: memory.forget))
            .searchable(text: $search, prompt: "Ara")
            .scrollDismissesKeyboard(.immediately)
    }
}

/// One thing that is remembered. A lock holds at once, a new wording is saved.
private struct MemoryDetail: View {
    /// How it was when the page was opened. The Mac may have written it anew since.
    let touched: MemoryEntry
    let memory: Memory
    let isMacThere: Bool
    @State private var text: String
    @State private var doomed: MemoryEntry?
    /// The owner is done here. What is still seen while the page goes away does not change any more.
    @State private var isLeaving = false
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colors) private var colors

    init(touched: MemoryEntry, memory: Memory, isMacThere: Bool) {
        self.touched = touched
        self.memory = memory
        self.isMacThere = isMacThere
        text = touched.text
    }

    var body: some View {
        MemoryEntryScreen(entry: entry, text: $text, standing: standing, actions: MemoryActions(setLocked: memory.lock, forget: forget, forgetPlace: { _ in }))
            .scrollDismissesKeyboard(.interactively)
            .toolbar {
                if entry.isLocked != nil, standing != .gone {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(action: save) { Label { Text("Kaydet") } icon: { Sign(.check) } }
                            .tint(colors.deep)
                            .disabled(!isMacThere || new.isEmpty || new == entry.text)
                    }
                }
            }
            // what he is writing stays
            .onChange(of: entry.text) { old, now in if text == old { text = now } }
            .modifier(Removal(title: localized("Kilitlemiştin, yine de unutayım mı?"), word: localized("Unut"), doomed: $doomed, name: \.text, remove: forgetNow))
    }

    private var row: Remembered? { memory.row(touched.id) }
    private var entry: MemoryEntry { row?.entry ?? touched }
    private var standing: MemoryStanding { row == nil && !isLeaving ? .gone : isMacThere ? .there : .macAway }
    private var new: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func forget(_ entry: MemoryEntry) {
        if entry.isLocked == true { doomed = entry } else { forgetNow(entry) }
    }

    private func forgetNow(_ entry: MemoryEntry) {
        isLeaving = true
        memory.forget(entry)
        dismiss()
    }

    /// If the Mac has dropped it meanwhile, the page says so and stays, with what he wrote.
    private func save() {
        guard let row else { return }
        isLeaving = true
        memory.change(row, to: new)
        dismiss()
    }
}

private struct ForgettingPage: View {
    let memory: Memory
    let isMacThere: Bool
    @State private var isAsking = false
    @State private var trouble: String?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ForgettingScreen(state: memory.state(isMacThere: isMacThere, places: Assistant.shared.savedPlaces, search: "")) { isAsking = true }
            .alert(localized("Her şeyi unutayım mı?"), isPresented: $isAsking) {
                Button(localized("Hepsini unut"), role: .destructive) {
                    // the places first: if the phone refuses, nothing is gone and he can try again
                    do {
                        try Assistant.shared.hands.arrivals.forget(Set(Assistant.shared.savedPlaces.map(\.id)))
                        memory.forgetEverything()
                        dismiss()
                    } catch { trouble = "\(error)" }
                }
                Button(localized("Vazgeç"), role: .cancel) {}
            } message: {
                Text(localized("Hakkında bildiklerim, öğrendiğim işler, hangi uygulamayı ne zaman kullandığın, kayıtlı yerlerin ve geçmişteki isteklerin silinir. Geri alınamaz."))
            }
            .modifier(Trouble(text: $trouble))
    }
}

private extension Memory {
    func state(isMacThere: Bool, places: [SavedPlace], search: String) -> MemoryState {
        MemoryState(isMacThere: isMacThere, isAlone: Assistant.shared.alone.isOn, entries: rows.map(\.entry), places: places, search: search)
    }

    /// For a list: what is locked is asked about first.
    func actions(doomed: Binding<MemoryEntry?>, doomedPlace: Binding<SavedPlace?>) -> MemoryActions {
        MemoryActions(setLocked: lock, forget: { entry in
            if entry.isLocked == true { doomed.wrappedValue = entry } else { self.forget(entry) }
        }, forgetPlace: { doomedPlace.wrappedValue = $0 })
    }

    // An entry that the Mac has dropped meanwhile is gone from the page as well, so there is nothing left to do about it.

    func lock(_ entry: MemoryEntry, _ isLocked: Bool) { if let row = row(entry.id) { lock(row, isLocked) } }
    func forget(_ entry: MemoryEntry) { if let row = row(entry.id) { forget(row) } }

    func row(_ id: Remembered.ID) -> Remembered? { rows.first { $0.id == id } }
}

private extension Remembered {
    var entry: MemoryEntry {
        kind == .habit ? .habit(id: id, pattern: text, reason: reason) : MemoryEntry(id: id, kind: kind.shown, text: text, reason: reason, isLocked: isLocked)
    }
}

private extension Remembered.Kind {
    var shown: MemoryKind {
        switch self {
        case .person: .person
        case .app: .app
        case .wish: .wish
        case .habit: .habit
        case .usage: .usage
        case .over: .over
        }
    }
}
