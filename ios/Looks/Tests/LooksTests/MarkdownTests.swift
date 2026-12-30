import Foundation
import Testing

@testable import Looks

@Suite("An answer in Markdown")
struct MarkdownTests {
    static let summary = "Belediye masrafın **yüzde kırkını** ödüyor. Son gün 15 Şubat.\n\n## Ne gerekiyor\n- Apartman *kararı*\n  - Çoğunluk yeter\n- Üç teklif\n\n1. Başvur.\n2. Bekle.\n\nPara altı ay içinde yatar."

    @Test("what was laid out for reading keeps its order, and nothing of it is lost")
    func blocks() throws {
        let answer = Answer(Self.summary, to: "Bunu özetle"), under = try #require(answer.unfolded)
        #expect(answer.isWritten)
        #expect(answer.essence == "Belediye masrafın yüzde kırkını ödüyor.")
        #expect(under.headline == "Belediye masrafın yüzde kırkını ödüyor. Son gün 15 Şubat.")
        #expect(under.blocks.map(\.text) == ["Ne gerekiyor", "Apartman kararı Çoğunluk yeter Üç teklif Başvur. Bekle.", "Para altı ay içinde yatar."])
        guard case let .points(points) = under.blocks[1] else { Issue.record("no points"); return }
        #expect(points.map(\.mark) == ["•", "•", "•", "1.", "2."])
        #expect(points.map(\.depth) == [0, 1, 0, 0, 0])
        #expect(points[0].text.runs.contains { $0.inlinePresentationIntent == .emphasized })
    }

    @Test("of an answer whose opening was said while it was written, only the rest is said")
    func afterTheOpening() {
        let opening = Markdown.aloud("Belediye masrafın **yüzde kırkını** ödüyor. Son gün 15 Şubat.")
        #expect(Markdown.aloud(Self.summary, after: opening) == "Ne gerekiyor. Apartman kararı. Çoğunluk yeter. Üç teklif. 1. Başvur. 2. Bekle. Para altı ay içinde yatar.")
        #expect(Markdown.aloud("Başka bir şey.", after: opening) == "Başka bir şey.")
        #expect(Markdown.aloud(Self.summary, after: Markdown.aloud(Self.summary)).isEmpty)
    }

    @Test("other apps and the voice get no signs")
    func plain() {
        #expect(Markdown.plain(Self.summary) == "Belediye masrafın yüzde kırkını ödüyor. Son gün 15 Şubat.\n\nNe gerekiyor\n• Apartman kararı\n  • Çoğunluk yeter\n• Üç teklif\n1. Başvur.\n2. Bekle.\n\nPara altı ay içinde yatar.")
        #expect(Markdown.opening(Self.summary) == "Belediye masrafın yüzde kırkını ödüyor. Son gün 15 Şubat.")
        #expect(Markdown.opening("## Özet\n- Bir\n\nŞu önemli.") == "Şu önemli.")
        #expect(Markdown.aloud("## Ne gerekiyor\n- Karar\n- Teklif var mı?") == "Ne gerekiyor. Karar. Teklif var mı?")
    }

    @Test("only of a long one the voice says no more than the opening")
    func long() {
        let points = String(repeating: "\n- Bir madde daha", count: 30)
        #expect(Markdown.isLong("Özeti bu.\n\n## Maddeler\(points)"))
        #expect(!Markdown.isLong(Self.summary) && !Markdown.isLong(Said.recipe) && !Markdown.isLong("**\(String(repeating: "uzun ", count: 100))son**"))
    }

    @Test("an answer without its signs is laid out as before", arguments: Said.all + ["2 * 3 = 6 ve 4 * 5 = 20", "#1 numara", "**", "a_b_c dosyası"])
    func others(text: String) {
        #expect(!Markdown.isIn(text))
        #expect(Markdown.plain(text) == text && Markdown.opening(text) == text && Markdown.aloud(text) == text)
    }

    @Test("one bold word makes no long answer")
    func short() {
        let answer = Answer("**Evet**, yarın açık.", to: "")
        #expect(answer.essence == "Evet, yarın açık." && answer.unfolded == nil)
    }

    @Test("a list with nothing above it is there as a whole", arguments: ["- **Bir**\n- İki", "| Yol | Süre |\n|---|---|\n| Uçak | 1 saat |\n| Tren | 5 saat |", "## Başlık\nBir söz."])
    func onlyList(text: String) throws {
        let under = try #require(Answer(text, to: "").unfolded)
        #expect(Answer.words(of: under) == Answer.words(of: Markdown.plain(text)))
    }

    @Test("a link is only its words, because the page of somebody else may have written it")
    func links() {
        let blocks = Markdown.blocks(of: "**Bak**: [banka](freefall://mac?address=1) ve <https://example.com>")
        guard case let .text(words)? = blocks.first else { Issue.record("no text"); return }
        #expect(words.plain == "Bak: banka ve https://example.com")
        #expect(words.runs.allSatisfy { $0.link == nil })
    }

    @Test("a table keeps its columns, also with a cell too few, and the next one is another")
    func table() throws {
        let text = "Üç yol var.\n\n| Yol | **Süre** | Ücret |\n|---|:-:|---|\n| Uçak | 1 saat | 90 € |\n| Tren | 5 saat |\n\n| Gün |\n|---|\n| Cuma |"
        let blocks = try #require(Answer(text, to: "").unfolded).blocks
        guard blocks.count == 2, case let .table(ways) = blocks[0], case let .table(days) = blocks[1] else { Issue.record("no tables: \(blocks)"); return }
        #expect(ways.names.map(\.plain) == ["Yol", "Süre", "Ücret"])
        #expect(ways.rows.map { $0.map(\.plain) } == [["Uçak", "1 saat", "90 €"], ["Tren", "5 saat"]])
        #expect(ways.points.map(\.text.plain) == ["Uçak, Süre: 1 saat, Ücret: 90 €", "Tren, Süre: 5 saat"])
        #expect(days.rows.map { $0.map(\.plain) } == [["Cuma"]])
    }

    @Test("in other apps a table becomes points, and code stays as it is, also when its end is missing")
    func others() {
        #expect(Markdown.plain("| Yol | Süre |\n|---|:-:|\n| Uçak | 1 saat |\n| Tren | 5 saat |") == "• Uçak, Süre: 1 saat\n• Tren, Süre: 5 saat")
        #expect(Markdown.plain("Çalıştır:\n```sh\nls  *.txt\n# not\n```") == "Çalıştır:\n\nls  *.txt\n# not")
        #expect(Markdown.plain("```\nls") == "ls")
        #expect(Markdown.plain("**İlk** satır\nikinci satır\n---\n> Alıntı") == "İlk satır\nikinci satır\n\nAlıntı")
    }

    @Test("signs that belong to nothing do no harm", arguments: ["## ", "||||", "| |\n| |", "**a", "```", "```\n```", "> ", "- **", "# #", "|a|"])
    func broken(text: String) { _ = (Answer(text, to: ""), Markdown.plain(text), Markdown.aloud(text)) }
}
