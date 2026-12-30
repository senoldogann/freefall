import Foundation
import Looks

/// The page "Geçmiş" in every state worth a look. All of it is made up.
@MainActor
enum PastSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            page("past", search: "", opened: entries[1].id),
            page("past-long", search: "", opened: entries[4].id),
            page("past-steps", search: "", opened: entries[2].id),
            page("past-found", search: "eczane", opened: nil),
            page("past-not-found", search: "bisiklet", opened: nil),
            PageSample("past-empty", bar: .done) { PastScreen(state: PastState(entries: [], search: "", opened: nil, now: now, isBusy: false), actions: .none) },
        ]
    }

    private static func page(_ name: String, search: String, opened: UUID?) -> PageSample {
        PageSample(name, bar: .done) { PastScreen(state: PastState(entries: entries, search: search, opened: opened, now: now, isBusy: false), actions: .none) }
    }

    /// Saturday morning, 26 December 2026.
    private static let now = moment(26, 9, 41)

    private static func moment(_ day: Int, _ hour: Int, _ minute: Int) -> Date {
        Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute)) ?? .distantPast
    }

    private static let entries = [
        (moment(26, 9, 38), "Yarın hava nasıl olacak?", "Oulu: yarın karlı, en yüksek 2°, en düşük -1°, yağış ihtimali %40.", true),
        (moment(26, 9, 12), "Yarın sabah 7'ye alarm kur", "Alarm yarın 07.00'de çalacak.", true),
        (moment(26, 8, 40), "Ali'ye geliyorum yaz", "Gönderildi.", true),
        (moment(25, 21, 15), "Netflix'i aç", "Mac'ine ulaşamadım, isteğini göndermedim. Bir daha söyle.", false),
        (moment(25, 18, 2), "Yakınımdaki açık eczaneleri söyle", Samples.answers[1].state.flight.status, true),
        (moment(25, 12, 30), "Beş dakikalık sayaç kur", "5 dakika başladı.", true),
        (moment(24, 20, 47), "Annemin son mesajında ne yazıyor", "Cevapladım.", true),
        (moment(24, 16, 20), "Karanlık modu aç", "Açtım.", true),
    ].enumerated().map { number, entry in PastRequest(id: UUID(), request: entry.1, result: entry.2, hasWorked: entry.3, date: entry.0, asker: nil, steps: number == 2 ? 7 : 0) }
}
