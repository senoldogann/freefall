import Looks
import Reflex
import SwiftUI

/// Fills the page "Hafıza" of the package with what the Mac remembers about the owner, and shows the pages behind it.
struct MemoryView: View {
    let memory: Memory
    let isMacThere: Bool
    @State private var search = ""
    @State private var doomed: MemoryEntry?

    var body: some View {
        let state = memory.state(isMacThere: isMacThere, search: search)
        Searchable(isEmpty: state.entries.isEmpty, search: $search, prompt: "Hafızada ara") { MemoryScreen(state: state, actions: memory.actions(doomed: $doomed)) }
            .modifier(LockedQuestion(doomed: $doomed, forget: memory.forget))
            .navigationDestination(for: MemoryPlace.self) { place in
                switch place {
                case let .entry(entry): MemoryDetail(touched: entry, memory: memory, isMacThere: isMacThere)
                case let .kind(kind): MemoryKindPage(kind: kind, memory: memory, isMacThere: isMacThere)
                case .forgetting: ForgettingPage(memory: memory, isMacThere: isMacThere)
                }
            }
    }
}

/// The same on its own, for whoever asks what is known about him.
struct MemorySheet: View {
    let memory: Memory
    let isMacThere: Bool
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            MemoryView(memory: memory, isMacThere: isMacThere)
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
        MemoryKindScreen(kind: kind, state: memory.state(isMacThere: isMacThere, search: search), actions: memory.actions(doomed: $doomed))
            .modifier(LockedQuestion(doomed: $doomed, forget: memory.forget))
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
        MemoryEntryScreen(entry: entry, text: $text, standing: standing, actions: MemoryActions(setLocked: memory.lock, forget: forget))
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
            .modifier(LockedQuestion(doomed: $doomed, forget: forgetNow))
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

/// He locked it so that it does not get lost, so he is asked first.
private struct LockedQuestion: ViewModifier {
    @Binding var doomed: MemoryEntry?
    let forget: (MemoryEntry) -> Void

    func body(content: Content) -> some View {
        content.alert("Kilitlemiştin, yine de unutayım mı?", isPresented: Binding { doomed != nil } set: { if !$0 { doomed = nil } }, presenting: doomed) { entry in
            Button("Unut", role: .destructive) { forget(entry) }
            Button("Vazgeç", role: .cancel) {}
        } message: { Text($0.text) }
    }
}

private struct ForgettingPage: View {
    let memory: Memory
    let isMacThere: Bool
    @State private var isAsking = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ForgettingScreen(state: memory.state(isMacThere: isMacThere, search: "")) { isAsking = true }
            .alert("Her şeyi unutayım mı?", isPresented: $isAsking) {
                Button("Hepsini unut", role: .destructive) {
                    memory.forgetEverything()
                    dismiss()
                }
                Button("Vazgeç", role: .cancel) {}
            } message: {
                Text("Hakkında bildiklerim, öğrendiğim işler, hangi uygulamayı ne zaman kullandığın ve geçmişteki isteklerin silinir. Geri alınamaz.")
            }
    }
}

private extension Memory {
    func state(isMacThere: Bool, search: String) -> MemoryState {
        MemoryState(isMacThere: isMacThere, entries: chapters.flatMap(\.rows).map(\.entry), search: search)
    }

    /// For a list: what is locked is asked about first.
    func actions(doomed: Binding<MemoryEntry?>) -> MemoryActions {
        MemoryActions(setLocked: lock, forget: { entry in
            if entry.isLocked == true { doomed.wrappedValue = entry } else { self.forget(entry) }
        })
    }

    // An entry that the Mac has dropped meanwhile is gone from the page as well, so there is nothing left to do about it.

    func lock(_ entry: MemoryEntry, _ isLocked: Bool) { if let row = row(entry.id) { lock(row, isLocked) } }
    func forget(_ entry: MemoryEntry) { if let row = row(entry.id) { forget(row) } }

    func row(_ id: Remembered.ID) -> Remembered? { chapters.lazy.flatMap(\.rows).first { $0.id == id } }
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

#if DEBUG
#Preview {
    let memory = Memory()
    memory.show([
        Remembered(id: "fact:1", kind: .person, text: "Annem dediğin kişi Fatma Hanım; ona hep WhatsApp'tan yazıyorsun.", reason: "16 Aralık'ta dedin: “annem dediğim rehberde Fatma Hanım”", isLocked: true),
        Remembered(id: "fact:3", kind: .wish, text: "Kahveyi sütlü içiyorsun.", reason: "25 Aralık'ta sen yazdın.", isLocked: false),
        Remembered(id: "habit:1", kind: .habit, text: "WhatsApp'tan …'ye … yaz", reason: "En son 25 Aralık'ta işe yaradı.", isLocked: nil),
    ])
    return MemorySheet(memory: memory, isMacThere: true).modifier(Dressed())
}
#endif
