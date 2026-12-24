import Reflex
import SwiftUI

/// Everything Freefall remembers about the owner: what, and why. Here he corrects it and has it forgotten.
struct MemoryView: View {
    let memory: Memory
    let isMacThere: Bool
    @State private var edited: Remembered?

    var body: some View {
        List {
            if !isMacThere {
                Label("Hafıza Mac'inde durur. Ona bağlanınca değiştirebilirsin.", systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.secondary)
            }
            ForEach(memory.chapters) { chapter in
                Section {
                    ForEach(chapter.rows) { row in
                        MemoryRow(row: row, memory: memory, edit: { edited = row }).disabled(!isMacThere)
                    }
                } header: {
                    Text(chapter.kind.title)
                } footer: {
                    Text(chapter.kind.explanation)
                }
            }
            if !memory.chapters.isEmpty {
                ForgetEverything(memory: memory).disabled(!isMacThere)
            }
        }
        .overlay {
            if memory.chapters.isEmpty {
                ContentUnavailableView {
                    Label("Henüz bir şey bilmiyorum", systemImage: "brain")
                } description: {
                    Text("Örneğin \"müziği bundan sonra hep Spotify'dan aç\" ya da \"annem dediğim Fatma Hanım\" de.")
                }
            }
        }
        .navigationTitle("Hafıza")
        .toolbarTitleDisplayMode(.inline)
        .sheet(item: $edited) { Rewriting(row: $0, memory: memory) }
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
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Bitti", systemImage: "checkmark") { dismiss() }
                    }
                }
        }
    }
}

private struct MemoryRow: View {
    let row: Remembered
    let memory: Memory
    let edit: () -> Void

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 3) {
                Text(row.text)
                Text(row.reason).font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            if row.isLocked == true {
                Image(systemName: "lock.fill").foregroundStyle(.secondary).accessibilityLabel("Kilitli")
            }
        }
        .accessibilityElement(children: .combine)
        .swipeActions {
            Button("Unut", systemImage: "trash", role: .destructive) { memory.forget(row) }
            if let isLocked = row.isLocked {
                lock(isLocked)
                Button("Düzelt", systemImage: "pencil", action: edit)
            }
        }
        .contextMenu {
            if let isLocked = row.isLocked {
                Button("Düzelt", systemImage: "pencil", action: edit)
                lock(isLocked)
            }
            Button("Unut", systemImage: "trash", role: .destructive) { memory.forget(row) }
        }
    }

    private func lock(_ isLocked: Bool) -> some View {
        Button(isLocked ? "Kilidi aç" : "Kilitle", systemImage: isLocked ? "lock.open" : "lock") { memory.lock(row, !isLocked) }
    }
}

private struct ForgetEverything: View {
    let memory: Memory
    @State private var isAsking = false

    var body: some View {
        Section {
            Button("Hepsini unut", role: .destructive) { isAsking = true }
                .confirmationDialog("Her şeyi unutayım mı?", isPresented: $isAsking, titleVisibility: .visible) {
                    Button("Hepsini unut", role: .destructive) { memory.forgetEverything() }
                } message: {
                    Text("Hakkında bildiklerim, öğrendiğim işler, hangi uygulamayı ne zaman kullandığın ve son yapılanlar silinir. Geri alınamaz.")
                }
        } footer: {
            Text("Şifreleri, kodları, kart ve kimlik numaralarını, sağlığınla ilgili şeyleri ve ekranda gördüklerimi hiç saklamam.")
        }
    }
}

/// One sentence, in his own words.
private struct Rewriting: View {
    let row: Remembered
    let memory: Memory
    @State private var text: String
    @Environment(\.dismiss) private var dismiss
    @FocusState private var isWriting: Bool

    init(row: Remembered, memory: Memory) {
        self.row = row
        self.memory = memory
        text = row.text
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Bilgi", text: $text, axis: .vertical).focused($isWriting)
                } footer: {
                    Text(row.reason)
                }
            }
            .navigationTitle("Düzelt")
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Vazgeç", systemImage: "xmark") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Kaydet", systemImage: "checkmark", action: save).disabled(new.isEmpty || new == row.text)
                }
            }
            .onAppear { isWriting = true }
        }
        .presentationDetents([.medium, .large])
    }

    private var new: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func save() {
        memory.change(row, to: new)
        dismiss()
    }
}

private extension Remembered.Kind {
    var title: LocalizedStringResource {
        switch self {
        case .person: "Kişiler ve yerler"
        case .app: "Uygulamalar"
        case .wish: "İsteklerin ve sana dair"
        case .habit: "Düşünmeden yaptıklarım"
        case .usage: "Telefonu kullanışın"
        case .over: "Artık geçerli değil"
        }
    }

    var explanation: LocalizedStringResource {
        switch self {
        case .person: "Bir adı söylediğinde kimi ya da nereyi kastettiğin."
        case .app: "Başka bir şey demezsen bunları kullanırım."
        case .wish: "Bir işi yaparken bunları göz önünde tutarım."
        case .habit: "Bir kez yaptığım işler. Benzerini söylediğinde hemen yaparım."
        case .usage: "Yalnızca hangi uygulamayı ne zaman açtığını sayarım, dört hafta boyunca. Banka, sağlık ve parola uygulamalarını saymam."
        case .over: "Kısa süre sonra kendiliğinden silinir."
        }
    }
}

#if DEBUG
#Preview {
    let memory = Memory()
    memory.show([
        Remembered(id: "fact:1", kind: .person, text: "Annem dediğin kişi Fatma Hanım; ona hep WhatsApp'tan yazılıyor.", reason: "16 Aralık'ta dedin: “annem dediğim rehberde Fatma Hanım”", isLocked: true),
        Remembered(id: "fact:2", kind: .app, text: "Müzik için Spotify kullanıyorsun.", reason: "24 Aralık'ta dedin: “müziği bundan sonra hep Spotify'dan aç”", isLocked: false),
        Remembered(id: "fact:3", kind: .wish, text: "Kahveyi sütlü içiyorsun.", reason: "25 Aralık'ta sen yazdın.", isLocked: false),
        Remembered(id: "habit:1", kind: .habit, text: "WhatsApp'tan …'ye … yaz", reason: "En son 25 Aralık'ta işe yaradı.", isLocked: nil),
        Remembered(id: "use:1", kind: .usage, text: "Spotify", reason: "Son 7 günde 5 gün, 12 kez.", isLocked: nil),
    ])
    return MemorySheet(memory: memory, isMacThere: true)
}
#endif
