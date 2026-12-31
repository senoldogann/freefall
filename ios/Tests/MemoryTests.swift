import Looks
import Reflex
import Testing

@testable import Freefall

/// Invented facts, and nothing here reaches a Mac.
@MainActor
@Suite("What the pages show of the memory is never an old list")
struct MemoryEntriesTests {
    private let one = Remembered(id: "fact:1", kind: .wish, text: "Deneme bir", reason: "Sen yazdın.", isLocked: false)
    private let two = Remembered(id: "habit:2", kind: .habit, text: "Deneme …'ye … yaz", reason: "İşe yaradı.", isLocked: nil)

    @Test("after every change of the rows the entries are made anew")
    func anew() {
        let memory = Memory()
        #expect(memory.entries.isEmpty)
        memory.show([one, two])
        #expect(memory.entries == [MemoryEntry(id: "fact:1", kind: .wish, text: "Deneme bir", reason: "Sen yazdın.", isLocked: false), .habit(id: "habit:2", pattern: "Deneme …'ye … yaz", reason: "İşe yaradı.")])
        memory.change(one, to: "Deneme üç")
        #expect(memory.entries.map(\.text) == ["Deneme üç", "Deneme birine mesaj yaz"])
        memory.lock(memory.rows[0], true)
        #expect(memory.entries.map(\.isLocked) == [true, nil])
        memory.forget(memory.rows[0])
        #expect(memory.entries.map(\.id) == ["habit:2"])
        memory.forgetEverything()
        #expect(memory.entries.isEmpty)
    }
}
