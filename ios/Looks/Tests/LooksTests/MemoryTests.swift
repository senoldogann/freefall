@testable import Looks
import Testing

@Suite("The pages Hafıza and Ses")
struct MemoryTests {
    private let entries = [
        MemoryEntry(id: "1", kind: .wish, text: "Kahveyi sütlü içiyorsun.", reason: "25 Aralık'ta sen yazdın.", isLocked: false),
        MemoryEntry(id: "2", kind: .app, text: "Müzik için Spotify kullanıyorsun.", reason: "24 Aralık'ta dedin: “ışıkları kapatınca aç”", isLocked: true),
        MemoryEntry(id: "3", kind: .habit, text: "İzmir'de hava", reason: "En son 2 Kasım'da işe yaradı.", isLocked: nil),
    ]

    @Test("it is found without Turkish letters, in any order and by its reason", arguments: [
        ("", ["1", "2", "3"]), ("  ", ["1", "2", "3"]), ("muzik", ["2"]), ("MÜZİK", ["2"]), ("spotify muzik", ["2"]), ("isiklari", ["2"]),
        ("izmir’de", ["3"]), ("aralık", ["1", "2"]), ("sütlü müzik", []),
    ])
    func found(search: String, ids: [String]) {
        #expect(MemoryState(isMacThere: true, isAlone: false, entries: entries, places: [], search: search).found.map(\.id) == ids)
    }

    @Test("a place is found by its name, and alone it is something that can be forgotten", arguments: [
        ("", ["home", "work"]), ("is", ["work"]), ("İŞ", ["work"]), ("ev", ["home"]), ("spotify", []),
    ])
    func places(search: String, ids: [String]) {
        let places = [SavedPlace(id: "home", name: "Ev"), SavedPlace(id: "work", name: "İş")]
        let state = MemoryState(isMacThere: false, isAlone: true, entries: [], places: places, search: search)
        #expect(state.foundPlaces.map(\.id) == ids)
        #expect(!state.isEmpty)
    }

    @Test("what differs every time is said in words where that is certain", arguments: [
        ("WhatsApp'tan …'ye … yaz", "WhatsApp'tan birine mesaj yaz"), ("…'ye yaz", "birine yaz"), ("…'ye git", "…'ye git"), ("App Store'da … sayfasını aç", "App Store'da … sayfasını aç"),
    ])
    func pattern(pattern: String, text: String) { #expect(MemoryEntry.readable(pattern) == text) }

    @Test("kinds come in the order of the page, and none is empty")
    func chapters() { #expect(MemoryState.chapters(of: entries).map(\.kind) == [.app, .wish, .habit]) }

    @Test("a chosen voice that is gone is told")
    func gone() {
        let ela = VoiceEntry(id: "ela", name: "Ela", character: ""), yelda = VoiceEntry(id: "yelda", name: "Yelda", character: "")
        let state = { VoiceState(isLoud: true, saysSteps: false, listensOn: true, hearsPhrase: true, voices: [yelda], chosen: $0, speaking: nil, isBusy: false) }
        #expect(state(yelda).problem == nil)
        #expect(state(ela).problem?.contains("Ela") == true)
    }
}
