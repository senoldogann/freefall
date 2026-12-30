import Looks
import SwiftUI

/// The page "Hafıza" in every state worth a look. All names and texts are made up.
@MainActor
enum MemorySamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            page("memory", MemoryState(isMacThere: true, isAlone: false, entries: few, places: places, search: "")),
            page("memory-places-alone", MemoryState(isMacThere: false, isAlone: true, entries: [], places: places, search: "")),
            page("memory-empty", MemoryState(isMacThere: true, isAlone: false, entries: [], places: [], search: "")),
            page("memory-away", MemoryState(isMacThere: false, isAlone: false, entries: Array(few.prefix(3)), places: [], search: "")),
            page("memory-empty-away", MemoryState(isMacThere: false, isAlone: false, entries: [], places: [], search: "")),
            page("memory-full", MemoryState(isMacThere: true, isAlone: false, entries: few.prefix(4) + many, places: [], search: "")),
            page("memory-found", MemoryState(isMacThere: true, isAlone: false, entries: few.prefix(4) + many, places: [], search: "muzik")),
            page("memory-not-found", MemoryState(isMacThere: true, isAlone: false, entries: few, places: [], search: "bisiklet")),
            PageSample("memory-kind", bar: .back) { MemoryKindScreen(kind: .habit, state: MemoryState(isMacThere: true, isAlone: false, entries: many, places: [], search: ""), actions: .none) },
            entry("memory-entry", few[0], .there, bar: .backAndSave),
            entry("memory-entry-gone", few[2], .gone, bar: .back),
            entry("memory-entry-habit", few[4], .there, bar: .back),
            entry("memory-entry-away", few[1], .macAway, bar: .back),
            PageSample("memory-forgetting", bar: .back) { ForgettingScreen(state: MemoryState(isMacThere: true, isAlone: false, entries: few.prefix(2) + many, places: places, search: ""), forget: {}) },
        ]
    }

    private static func page(_ name: String, _ state: MemoryState) -> PageSample { PageSample(name, bar: .back) { MemoryScreen(state: state, actions: .none) } }

    private static func entry(_ name: String, _ entry: MemoryEntry, _ standing: MemoryStanding, bar: PageSample.Bar) -> PageSample {
        PageSample(name, bar: bar) { MemoryEntryScreen(entry: entry, text: .constant(standing == .gone ? "Kahveyi sütsüz içiyorsun." : entry.text), standing: standing, actions: .none) }
    }

    private static var places: [SavedPlace] { [
        SavedPlace(id: "home", name: said("Ev", "Home")),
        SavedPlace(id: "work", name: said("İş", "Work")),
        SavedPlace(id: "yazlık", name: "Yazlık"),
    ] }

    private static let few = [
        MemoryEntry(id: "fact:1", kind: .person, text: "Annem dediğin kişi Fatma Hanım; ona hep WhatsApp'tan yazıyorsun.", reason: "16 Aralık'ta dedin: “annem dediğim rehberde Fatma Hanım, ona bundan sonra hep WhatsApp'tan yaz, mesaj uygulamasından değil”", isLocked: true),
        MemoryEntry(id: "fact:2", kind: .app, text: "Müzik için Spotify kullanıyorsun.", reason: "24 Aralık'ta dedin: “müziği bundan sonra hep Spotify'dan aç”", isLocked: false),
        MemoryEntry(id: "fact:3", kind: .wish, text: "Kahveyi sütlü içiyorsun.", reason: "25 Aralık'ta sen yazdın.", isLocked: false),
        MemoryEntry(id: "fact:4", kind: .wish, text: "Cevapların kısa olmasını istiyorsun.", reason: "20 Aralık'ta onayladın: “uzatma, kısaca söyle”", isLocked: true),
        MemoryEntry.habit(id: "habit:1", pattern: "WhatsApp'tan …'ye … yaz", reason: "En son 25 Aralık'ta işe yaradı."),
        MemoryEntry(id: "use:1", kind: .usage, text: "Spotify", reason: "Son 7 günde 5 gün, 12 kez.", isLocked: nil),
        MemoryEntry(id: "fact:5", kind: .over, text: "Bu hafta İzmir'desin.", reason: "14 Aralık'ta bitti.", isLocked: nil),
    ]

    /// Like the Mac sends them: every pattern and every app once, the newest ones and those that are used most first.
    private static let many = zip(patterns, 0...).map { pattern, age in
        MemoryEntry.habit(id: "habit:\(pattern)", pattern: pattern, reason: "En son \(25 - age) Aralık'ta işe yaradı.")
    } + zip(apps, 0...).map { app, place in
        MemoryEntry(id: "use:\(app)", kind: .usage, text: app, reason: "Son 7 günde \(7 - place / 2) gün, \(48 - place * 5) kez.", isLocked: nil)
    }

    private static let patterns = [
        "Spotify'da … çal", "App Store'da … sayfasını aç", "Haritalar'da en yakın … göster", "Ayarlar'da bildirimleri aç", "WhatsApp'tan …'ye … yaz", "YouTube Music'te müzik listemi aç",
        "Safari'de … ara", "Takvim'de yarını göster", "Hava Durumu'nda … aç", "Notlar'da … ara", "Hesap Makinesi'ni aç", "Ayarlar'da pil sayfasını aç",
    ]
    private static let apps = ["Safari", "WhatsApp", "Spotify", "YouTube Music", "Anımsatıcılar", "Haritalar", "Notlar", "Takvim", "Hava Durumu"]
}
