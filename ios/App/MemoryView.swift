import Looks
import Reflex
import SwiftUI

/// Everything Freefall remembers about the owner: what, and why. Here he corrects it and has it forgotten.
struct MemoryView: View {
    let memory: Memory
    let isMacThere: Bool

    var body: some View {
        Page {
            if !isMacThere {
                Section {
                    Label { Text(memory.chapters.isEmpty ? "Hafıza Mac'inde durur. Ona bağlanınca burada görürsün." : "Hafıza Mac'inde durur, bunlar son bildiklerim. Ona bağlanınca değiştirebilirsin.") } icon: { Sign(.warning) }.foregroundStyle(.soft)
                }
            } else if memory.chapters.isEmpty {
                Section {
                    Text("Henüz bir şey bilmiyorum. Örneğin \"müziği bundan sonra hep Spotify'dan aç\" ya da \"annem dediğim Fatma Hanım\" de.").foregroundStyle(.soft)
                }
            }
            ForEach(memory.chapters) { chapter in
                Section {
                    ForEach(chapter.rows) { row in
                        MemoryRow(row: row, memory: memory).disabled(!isMacThere)
                    }
                } header: {
                    Header(chapter.kind.title)
                } footer: {
                    Footer(chapter.kind.explanation)
                }
            }
            if !memory.chapters.isEmpty {
                ForgetEverything(memory: memory).disabled(!isMacThere)
            }
        }
        .navigationTitle("Hafıza")
    }
}

/// The same on its own, for whoever asks what is known about him.
struct MemorySheet: View {
    let memory: Memory
    let isMacThere: Bool
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colors) private var colors

    var body: some View {
        NavigationStack {
            MemoryView(memory: memory, isMacThere: isMacThere)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button { dismiss() } label: { Label { Text("Bitti") } icon: { Sign(.check) } }.tint(colors.deep)
                    }
                }
        }
    }
}

private struct MemoryRow: View {
    let row: Remembered
    let memory: Memory
    @Environment(\.colors) private var colors

    var body: some View {
        NavigationLink {
            MemoryDetail(row: row, memory: memory)
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(row.text)
                HStack(alignment: .firstTextBaseline, spacing: 5) {
                    if row.isLocked == true { Sign(.lock).accessibilityElement().accessibilityLabel("Kilitli") }
                    Text(row.reason)
                }
                .typeset(\.detail)
                .foregroundStyle(.soft)
            }
        }
        .swipeActions {
            Button(role: .destructive) { memory.forget(row) } label: { Label { Text("Unut") } icon: { Sign(.trash) } }
            if let isLocked = row.isLocked {
                Button { memory.lock(row, !isLocked) } label: {
                    Label { Text(isLocked ? "Kilidi aç" : "Kilitle") } icon: { Sign(isLocked ? .unlock : .lock) }
                }
                .tint(colors.deep)
            }
        }
    }
}

/// One thing that is remembered, and all he can do about it.
private struct MemoryDetail: View {
    let row: Remembered
    let memory: Memory
    @State private var text: String
    @State private var isLocked: Bool
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colors) private var colors

    init(row: Remembered, memory: Memory) {
        self.row = row
        self.memory = memory
        text = row.text
        isLocked = row.isLocked == true
    }

    var body: some View {
        Page {
            Section {
                if row.isLocked == nil { Text(row.text) } else { TextField("Bilgi", text: $text, axis: .vertical) }
            } footer: {
                Text(row.reason).typeset(\.detail).foregroundStyle(.soft)
            }
            if row.isLocked != nil {
                Section {
                    Toggle("Kilitli", isOn: $isLocked).tint(colors.deep)
                } footer: {
                    Footer("Kilitliyken konuşurken söylediklerinle değişmez, yalnızca burada değişir.")
                }
            }
            Section {
                PageButton("Unut", role: .destructive) {
                    memory.forget(row)
                    dismiss()
                }
            }
        }
        .navigationTitle(row.kind.title)
        .toolbar {
            if row.isLocked != nil {
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { Label { Text("Kaydet") } icon: { Sign(.check) } }
                        .tint(colors.deep)
                        .disabled(new.isEmpty || (new == row.text && isLocked == row.isLocked))
                }
            }
        }
    }

    private var new: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func save() {
        if new != row.text { memory.change(row, to: new) }
        if isLocked != row.isLocked { memory.lock(row, isLocked) }
        dismiss()
    }
}

private struct ForgetEverything: View {
    let memory: Memory
    @State private var isAsking = false

    var body: some View {
        Section {
            PageButton("Hepsini unut", role: .destructive) { isAsking = true }
                .confirmationDialog("Her şeyi unutayım mı?", isPresented: $isAsking, titleVisibility: .visible) {
                    Button("Hepsini unut", role: .destructive) { memory.forgetEverything() }
                } message: {
                    Text("Hakkında bildiklerim, öğrendiğim işler, hangi uygulamayı ne zaman kullandığın ve son yapılanlar silinir. Geri alınamaz.")
                }
        } footer: {
            Footer("Şifreleri, kodları, kart ve kimlik numaralarını, para ve sağlık konularını, ekranda gördüklerimi saklamam.")
        }
    }
}

private extension Remembered.Kind {
    var title: LocalizedStringKey {
        switch self {
        case .person: "Kişiler ve yerler"
        case .app: "Uygulamalar"
        case .wish: "Sana dair"
        case .habit: "Düşünmeden yaptıklarım"
        case .usage: "Telefonu kullanışın"
        case .over: "Artık geçerli değil"
        }
    }

    var explanation: LocalizedStringKey {
        switch self {
        case .person: "Bir adı söylediğinde kimi ya da nereyi kastettiğin."
        case .app: "Başka bir şey demezsen bunları kullanırım."
        case .wish: "Bir işi yaparken bunları göz önünde tutarım."
        case .habit: "Bir kez yaptığım işler. Benzerini söylediğinde hemen yaparım."
        case .usage: "Yalnızca hangi uygulamayı ne zaman açtığını sayarım, dört hafta boyunca. Banka, sağlık ve parola uygulamalarını saymam."
        case .over: "30 gün sonra kendiliğinden silinir."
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
    return MemorySheet(memory: memory, isMacThere: true).modifier(Dressed())
}
#endif
