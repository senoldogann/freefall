@testable import Looks
import Foundation
import Testing

/// The search reads a text that each entry made ready once. It has to find what it found when it made it ready for every letter.
@Suite("The search of Hafıza finds the same")
struct MemorySearchTests {
    private static let sentences = [
        "Annem dediğin kişi Fatma Hanım; ona hep WhatsApp'tan yazıyorsun.", "IŞIKLARI ISPARTA'DA KAPATINCA MÜZİK AÇILIR.", "İzmir’de hava, İstanbul'da trafik",
        "ığdır IĞDIR Iğdır İğdır iğdır", "I\u{307}ncir ile i\u{307}ncir", "Çöğüşö ÇÖĞÜŞÖ âîû", "Müzik için Spotify kullanıyorsun.", "Cafe\u{301} ve café",
        "He drinks coffee with milk at the Office", "Straße, ﬁle and ＦＵＬＬwidth", "satır\nsonu\tve sekme", "emoji 🎧 ve 24.12 saat 08:00", "", "’’ '' ı i I İ",
    ]
    private static let reasons = ["16 Aralık'ta dedin: “müziği bundan sonra hep Spotify'dan aç”", "Son 7 günde 5 gün, 12 kez.", "En son 2 Kasım'da işe yaradı.", "", "İ"]

    private static func entries(_ count: Int) -> [MemoryEntry] {
        (0..<count).map { MemoryEntry(id: "\($0)", kind: MemoryKind.allCases[$0 % MemoryKind.allCases.count], text: sentences[$0 % sentences.count], reason: reasons[($0 / 3) % reasons.count], isLocked: nil) }
    }

    /// Every word there is, as it stands, shouted both ways, without its marks, cut short, in pairs and turned round.
    private static let queries: [String] = {
        let tr = Locale(identifier: "tr_TR")
        let words = (sentences + reasons).flatMap { $0.split(whereSeparator: \.isWhitespace).map(String.init) }
        var all = ["", " ", " \n\t ", "bisiklet", "yok böyle", "izmir'de", "izmir’de", "straße", "strasse", "file", "full", "ig\u{306}dir"]
        for word in words {
            all += [word, word.uppercased(with: tr), word.uppercased(), word.lowercased(with: tr), word.folding(options: .diacriticInsensitive, locale: nil), String(word.prefix(3)), String(word.suffix(3)), String(word.dropFirst())]
        }
        all += zip(words, words.dropFirst()).map { "\($0) \($1)" }
        all += zip(words, words.dropFirst(7)).map { "\($1)  \($0)" }
        return Array(Set(all)).sorted()
    }()

    /// The search as it was.
    private static func original(_ entries: [MemoryEntry], _ search: String) -> [MemoryEntry] {
        let words = Finding.words(of: search)
        guard !words.isEmpty else { return entries }
        return entries.filter { entry in
            let text = Finding.plain("\(entry.text) \(entry.reason)")
            return words.allSatisfy(text.contains)
        }
    }

    private static func found(_ entries: [MemoryEntry], _ search: String) -> [MemoryEntry] {
        MemoryState(isMacThere: true, isAlone: false, entries: entries, places: [], search: search).found
    }

    @Test("for hundreds of searches in Turkish and English")
    func many() {
        let entries = Self.entries(Self.sentences.count * Self.reasons.count)
        #expect(Self.queries.count >= 500)
        var partly = 0
        for search in Self.queries {
            let found = Self.found(entries, search)
            #expect(found == Self.original(entries, search), "\(search.debugDescription)")
            if !found.isEmpty, found.count < entries.count { partly += 1 }
        }
        // or nothing was told apart and the comparison means nothing
        #expect(partly > Self.queries.count / 2)
    }

    @Test("among five thousand entries", arguments: ["", "spotify", "MÜZİK spotify", "isiklari isparta", "izmir’de", "IĞDIR", "incir", "coffee office", "aralik 16", "i", "bisiklet"])
    func thousands(search: String) {
        let entries = Self.entries(5_000)
        #expect(Self.found(entries, search).map(\.id) == Self.original(entries, search).map(\.id))
    }

    @Test("a habit is found by the words it is shown in, not by its pattern")
    func habit() {
        let entries = [MemoryEntry.habit(id: "h", pattern: "WhatsApp'tan …'ye … yaz", reason: "")]
        #expect(Self.found(entries, "birine mesaj").map(\.id) == ["h"])
        #expect(Self.found(entries, "…").isEmpty)
    }

    @Test("two that are written with other signs for the same letters stay equal and are found alike")
    func equal() {
        let one = MemoryEntry(id: "1", kind: .wish, text: "İncir Café".precomposedStringWithCanonicalMapping, reason: "Ağaç", isLocked: nil)
        let other = MemoryEntry(id: "1", kind: .wish, text: "İncir Café".decomposedStringWithCanonicalMapping, reason: "Ağaç".decomposedStringWithCanonicalMapping, isLocked: nil)
        #expect(one == other && one.hashValue == other.hashValue)
        for search in ["incir", "cafe", "agac", "İNCİR CAFÉ"] { #expect(Self.found([one], search) == Self.found([other], search) && !Self.found([one], search).isEmpty) }
    }
}
