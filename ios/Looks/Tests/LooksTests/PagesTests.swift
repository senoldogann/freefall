@testable import Looks
import LooksStudio
import SwiftUI
import Testing

@MainActor
@Suite("Pages of the settings")
struct PagesTests {
    /// The longest words of the pages in each kind of text, and the room it has on the smaller iPhone: a card, and in it a row
    /// with an arrow, or with a sign and a button.
    private static let longest: [(cut: @Sendable (TypeStyle) -> Cut, words: [String], room: CGFloat)] = [
        ({ $0.pageTitle }, ["Planlananlar", "Permissions", "Appearance"], 338),
        ({ $0.body }, ["Anımsatıcılar", "Planlananlar", "Bulunduğun", "Notifications", "Accessibility"], 300),
        ({ $0.heading }, ["OpenRouter", "bilmiyorum", "connection", "everything"], 300),
        ({ $0.label }, ["Uygulamalar", "saklamadıklarım", "Saklanacaklar", "permissions", "Appearance"], 338),
        ({ $0.detail }, ["uygulamasından", "Kendiliğinden", "gönderilmez.", "büyütebilirsin.", "verification", "permissions.", "notifications"], 260),
    ]

    @Test("even the longest word stays whole at the largest text size, in every look and with every font", arguments: Look.all, [nil] + Family.allCases)
    func words(look: Look, family: Family?) throws {
        try Fonts.register()
        let taste = Taste(look: look.id, family: family, size: .system)
        for (cut, words, room) in Self.longest {
            for word in words {
                let width = Survey.width(of: PageText(word, cut: cut).wearing(taste).dynamicTypeSize(.accessibility5))
                #expect(width <= room, "\(word) is \(width.rounded()) wide")
            }
        }
    }

    @Test("the connection never promises more than there is")
    func connection() {
        #expect(Connection(isMacThere: true, isAlone: false, outside: .everywhere).detail == "Dışarıda da çalışırım")
        #expect(Connection(isMacThere: true, isAlone: false, outside: .everywhere).advice == nil)
        #expect(Connection(isMacThere: false, isAlone: false, outside: .onlyAtHome).detail.contains("aynı Wi-Fi"))
        #expect(Connection(isMacThere: true, isAlone: false, outside: .onlyAtHome).advice?.contains("Tailscale") == true)
        #expect(Connection(isMacThere: false, isAlone: false, outside: .incomplete).detail.contains("aynı Wi-Fi"))
    }

    @Test("how many permissions are given is said the same way everywhere, with the right ending", arguments: [
        (0, "4 iznin 0'ı verildi"), (1, "4 iznin 1'i verildi"), (2, "4 iznin 2'si verildi"), (3, "4 iznin 3'ü verildi"), (4, "4 iznin 4'ü verildi"),
    ])
    func permissions(given: Int, summary: String) {
        let all = (0..<4).map { PermissionState(id: "\($0)", title: "", glyph: .key, answer: $0 < given ? .given : .open) }
        #expect(all.summary == summary)
    }
}
