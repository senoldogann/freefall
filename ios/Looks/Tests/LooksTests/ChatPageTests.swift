import Foundation
import Testing

@testable import Looks

@Suite("An answer while it is written")
struct WritingTests {
    static let answer = """
    Listeye **baktım**. Un ve *kabartma tozu* tamam, `iki şey` eksik:

    - Yarım litre süt
    - Yumurta, **üç tane**
      1. Hamur için iki
      2. Üstü için bir

    ## Ne yapıyorum
    Önce hamuru yoğuruyorum.
    Sonra [tarif sayfasını](https://example.com/a_(b)) okuyorum.

    | Ne | Ne kadar |
    |---|---|
    | Hamur | 20 dakika |
    | Fırın | 35 dakika |

    ```swift
    let plan = ["a", "b"]

    print(plan)
    ```
    2 * 3 = 6 ve a_b_c dosyası, hepsi bu.
    """

    /// All texts that are seen one after the other, letter by letter.
    private static func beginnings(of text: String) -> [String] { text.indices.map { String(text[..<$0]) } + [text] }

    private static func plain(_ blocks: [ChatBlock]) -> String { blocks.map(\.content.text).joined(separator: "\n") }

    @Test("read piece by piece it is the same as read at once, wherever the pieces end", arguments: [1, 3, 7, 40, 1000])
    func sameInTheEnd(size: Int) {
        var text = ChatText()
        for (place, beginning) in Self.beginnings(of: Self.answer).enumerated() where place.isMultiple(of: size) { text.show(beginning) }
        text.showWhole(Self.answer)
        #expect(text.blocks == ChatText(Self.answer).blocks)
    }

    @Test("no sign of Markdown is seen before it is closed, not for one letter")
    func noSigns() {
        var text = ChatText()
        for beginning in Self.beginnings(of: Self.answer) {
            text.show(beginning)
            for block in text.blocks {
                // in code and in a sum they are letters
                if case .code = block.content { continue }
                let seen = block.content.text.replacing("a_b_c", with: "").replacing("2 * 3", with: "")
                let signs = #/[*`|#\[\]]|\(http/#
                #expect(!seen.contains(signs), "\(seen)")
            }
        }
    }

    @Test("what was finished never changes, so that nothing above is laid out again")
    func finishedStays() {
        var text = ChatText(), before: [ChatBlock] = []
        for beginning in Self.beginnings(of: Self.answer) {
            text.show(beginning)
            // all but the last one that was there stays as it was
            #expect(text.blocks.prefix(max(before.count - 1, 0)) == before.dropLast())
            before = text.blocks
        }
    }

    @Test("open signs get an end", arguments: [
        ("**Son", "**Son**"), ("**Son ", "**Son**"), ("**Son gün*", "**Son gün**"), ("Son **", "Son"), ("bir `kod", "bir `kod`"), ("bir `", "bir"), ("*a **b", "*a **b***"), ("***a", "***a***"),
        ("~~eski", "~~eski~~"), ("[söz](https://ex", "söz"), ("[söz]", "söz"), ("[sö", "sö"), ("bak: ![res", "bak:"), ("2 * 3", "2 * 3"), ("a_b", "a_b"), ("bir [1] iki", "bir [1] iki"), ("**[", ""),
        ("-", ""), ("1.", ""), ("##", ""), ("| a | b", ""), ("``", ""), ("2026", "2026"), ("**a** ve *b", "**a** ve *b*"),
    ])
    func closed(open: String, shown: String) { #expect(OpenMarkdown.closed(open) == shown) }
}

@Suite("The pace of an answer")
struct StreamPacerTests {
    private static let words = (0..<60).map { "kelime\($0) " }.joined()

    @Test("much at once is caught up within a third of a second, and word by word")
    func burst() {
        var pacer = StreamPacer()
        pacer.receive("Tamam. ", at: 0)
        #expect(pacer.revealed(at: 0) == 7)
        pacer.receive("Tamam. " + Self.words, at: 1)
        let seen = stride(from: 1.0, through: 1.3, by: 0.05).map { pacer.revealed(at: $0) }
        #expect(seen == seen.sorted() && Set(seen).count == seen.count)
        #expect(seen.last == 7 + Self.words.utf8.count && !pacer.isWaiting(at: 1.3))
    }

    @Test("a slow stream flows: between two pieces there is no long rest")
    func slow() {
        var pacer = StreamPacer(), text = "", changes: [Double] = [], before = 0
        for piece in 0..<20 {
            text += "bir iki üç dört "
            pacer.receive(text, at: Double(piece) * 0.25)
            for moment in 0..<25 {
                let time = (Double(piece) * 25 + Double(moment)) / 100
                if pacer.revealed(at: time) != before { (before, changes) = (pacer.revealed(at: time), changes + [time]) }
            }
        }
        // after the first pieces it knows how fast they come
        let rests = zip(changes, changes.dropFirst()).map { $1 - $0 }.dropFirst(8)
        #expect((rests.max() ?? 1) < 0.1, "\(rests)")
    }

    @Test("half a word waits for its rest, but not for long")
    func halfWord() {
        var pacer = StreamPacer()
        pacer.receive("Bir kel", at: 0)
        #expect(pacer.revealed(at: 0.4) == 4 && pacer.revealed(at: 0.6) == 7)
        pacer.receive("Bir kelime daha ", at: 0.7)
        #expect(pacer.revealed(at: 0.7) >= 7 && pacer.revealed(at: 1.0) == 16)
    }

    @Test("a row of a table comes as a whole, and the end comes quickly")
    func rows() {
        var pacer = StreamPacer()
        pacer.receive("Bak:\n", at: 0)
        pacer.receive("Bak:\n| Gün | Ko", at: 0.1)
        #expect(pacer.revealed(at: 0.3) == 5)
        pacer.receive("Bak:\n| Gün | Konu |\nve ", at: 0.35)
        #expect(pacer.revealed(at: 0.7) == "Bak:\n| Gün | Konu |\nve ".utf8.count)
        pacer.receive("Bak:\n| Gün | Konu |\nve son", at: 0.8)
        pacer.finish(at: 0.8)
        #expect(!pacer.isWaiting(at: 1.0))
    }

    @MainActor
    @Test("new words fade in once, and the answer takes over what was seen without a jump")
    func handover() {
        let told = ToldTexts(), entry = UUID(), answer = "Listeye **baktım**. İki şey eksik."
        told.writing.receive("Listeye **bak", isStill: false, at: 0)
        #expect(told.writing.shown.first?.arrivals == [Arrival(start: 0, time: 0)])
        told.writing.receive("Listeye **baktım**. İki ", isStill: false, at: 0.1)
        told.writing.advance(to: 0.15)
        let seen = told.writing.shown
        #expect(seen.first?.arrivals.count == 2)
        #expect(told.reveal(for: UUID(), text: "Başka bir cevap.", isNewest: true) == nil)
        let taken = told.reveal(for: entry, text: answer, isNewest: true)
        #expect(taken?.shown == seen && told.reveal(for: entry, text: answer, isNewest: false) === taken && told.writing.received.isEmpty)
        taken?.finish(answer, isStill: false, at: 0.2)
        taken?.advance(to: 0.41)
        taken?.advance(to: 0.7)
        #expect(taken?.shown.map(\.block) == ChatText(answer).blocks && taken?.shown.allSatisfy(\.arrivals.isEmpty) == true)
    }

    @MainActor
    @Test("with Reduce Motion it is there at once")
    func still() {
        let reveal = Reveal()
        reveal.receive("Bir iki üç **dört", isStill: true, at: 0)
        #expect(reveal.shown.map(\.block.content.text) == ["Bir iki üç dört"] && reveal.shown.allSatisfy(\.arrivals.isEmpty))
    }
}

@Suite("The speed of an answer", .serialized)
struct WritingSpeedTests {
    /// What the page has to work out before it draws: 2,500 letters in pieces of 25, twelve times a second, looked at thirty times a second. The page itself is
    /// measured by `swift run LooksShots chats speed`.
    @MainActor
    @Test("no piece of a long answer is read for longer than a frame has room for")
    func reading() {
        let whole = String(String(repeating: WritingTests.answer + "\n\n", count: 8).prefix(2500)), reveal = Reveal(), clock = ContinuousClock()
        var times: [Duration] = [], end = whole.startIndex, tick = 0
        while end < whole.endIndex || tick < 320 {
            let now = Double(tick) / 30
            times.append(clock.measure {
                if end < whole.endIndex, Double(tick) * 12 / 30 >= Double(whole.distance(from: whole.startIndex, to: end)) / 25 {
                    end = whole.index(end, offsetBy: 25, limitedBy: whole.endIndex) ?? whole.endIndex
                    reveal.receive(String(whole[..<end]), isStill: false, at: now)
                }
                reveal.advance(to: now)
            })
            tick += 1
        }
        let last = Double(tick) / 30
        reveal.finish(whole, isStill: false, at: last)
        reveal.advance(to: last + 1)
        let sorted = times.map { $0 / .milliseconds(1) }.sorted()
        print("reading a piece: median \(sorted[sorted.count / 2]) ms, worst \(sorted[sorted.count - 1]) ms, \(sorted.count) times")
        // the median, because a machine with other work to do now and then takes its time
        #expect(sorted[sorted.count / 2] < 4)
        #expect(reveal.shown.map(\.block) == ChatText(whole).blocks)
    }
}

@Suite("The rows of a chat")
struct ChatRowTests {
    private static func step(_ text: String, _ doing: Doing, _ state: ChatStep.State) -> ChatStep { ChatStep(text: text, doing: doing, state: state) }

    private static let steps = [
        step("Harita açılıyor", .opening, .done), step("Saatler okunuyor", .reading, .done), step("Düşünüyor", .thinking, .done), step("Notlar açılıyor", .opening, .done), step("Harita açılıyor", .opening, .done),
        step("Yorumlar okunuyor", .reading, .done), step("Fiyatlar okunuyor", .reading, .done),
    ]

    @Test("steps fold into one sentence by what was done")
    func sentence() {
        #expect(ChatRun(Self.steps, isLast: false).sentence == "2 uygulama açtı, 3 sayfa okudu")
        #expect(ChatRun(Self.steps + [Self.step("Kaydet", .pressing, .failed)], isLast: false).sentence == "2 uygulama açtı, 3 sayfa okudu, 1 adım olmadı")
        #expect(ChatRun([Self.step("a", .searching, .done), Self.step("b", .searching, .done)], isLast: false).sentence == "İnternette 2 arama yaptı")
        #expect(ChatRun([Self.step("a", .thinking, .done), Self.step("b", .waiting, .done)], isLast: false).sentence == "Düşündü, bekledi")
        Language.$rehearsed.withValue(.english) {
            #expect(ChatRun(Self.steps, isLast: false).sentence == "Opened 2 apps, read 3 pages")
            #expect(ChatRun([Self.step("a", .opening, .done), Self.step("b", .reading, .done)], isLast: false).sentence == "Opened 1 app, read 1 page")
        }
    }

    @Test("only the last step of a chat that is under way goes on, and one step alone is not folded")
    func live() {
        let steps = Self.steps + [Self.step("Takvim açılıyor", .opening, .running)]
        #expect(ChatRun(steps, isLast: true).live?.text == "Takvim açılıyor" && ChatRun(steps, isLast: true).done.count == 7)
        #expect(ChatRun(steps, isLast: false).live == nil && ChatRun(steps, isLast: false).done.count == 8)
        #expect(!ChatRun([steps[0]], isLast: false).isFolded && ChatRun(steps, isLast: true).isFolded && !ChatRun([steps[7]], isLast: true).isFolded)
        #expect(ChatRun(Self.steps, isLast: false).glyph == .open)
    }

    @Test("helpers stand below what called them and above their notes")
    func helpers() {
        let at = Date(timeIntervalSince1970: 0), helpers = [ChatHelper(name: "Roma", line: "", state: .waiting)]
        let said = ChatEntry(at: at, kind: .said("a", [])), told = ChatEntry(at: at, kind: .told("b")), note = ChatEntry(at: at, kind: .note(from: "a", to: "b", text: "c"))
        let places = { (entries: [ChatEntry]) in ChatLine.lines(of: entries, helpers: helpers, isUnderWay: true).firstIndex { $0.id == .helpers } }
        #expect(places([said, told, note, told]) == 2)
        #expect(places([said, note, told]) == 1)
        #expect(places([said, told, said]) == 3)
        #expect(ChatLine.lines(of: [said, told], helpers: [], isUnderWay: true).count == 2)
    }

    @Test("it follows the end until he scrolls up, and again once he is back")
    func following() {
        #expect(Following.next(true, isAtEnd: false, isDrawnBack: false), "the answer grew")
        #expect(!Following.next(true, isAtEnd: false, isDrawnBack: true))
        #expect(!Following.next(false, isAtEnd: false, isDrawnBack: false), "it grows while he reads further up")
        #expect(Following.next(false, isAtEnd: true, isDrawnBack: false))
    }

    @Test("as many of the newest entries as fill a page are drawn when it opens, and no more")
    func newest() {
        let at = Date(timeIntervalSince1970: 0)
        let said = ChatEntry(at: at, kind: .said("a", [])), told = { (rows: Int) in ChatEntry(at: at, kind: .told(Array(repeating: "b", count: rows).joined(separator: "\n"))) }
        let short = (0..<30).flatMap { _ in [ChatEntry(at: at, kind: .said("a", [])), told(1)] }
        #expect(ChatLine.newest(of: [], scale: 1) == nil)
        #expect(ChatLine.newest(of: [said, told(1)], scale: 1) == said.id, "all of it is less than a page")
        // 62 and 34 points for each of the two
        #expect(ChatLine.newest(of: short, scale: 1) == short[60 - 20].id)
        let long = told(200)
        #expect(ChatLine.newest(of: short + [long], scale: 1) == long.id)
        #expect(ChatLine.newest(of: short + [long, said], scale: 1) == long.id)
        // smaller letters need more entries
        #expect(ChatLine.newest(of: short, scale: 0.7) == short[60 - 24].id)
        #expect(Left(320, page: 874) == .little && Left(321, page: 874) == .page && Left(875, page: 874) == .many)
    }

    @Test("the round key sends what is written, stops what is under way, and rests")
    func roundKey() {
        #expect(RoundKey.now(hasWords: true, isLoading: false, isListening: false, isUnderWay: true) == .send)
        #expect(RoundKey.now(hasWords: false, isLoading: false, isListening: false, isUnderWay: true) == .stop)
        #expect(RoundKey.now(hasWords: false, isLoading: false, isListening: false, isUnderWay: false) == .rest)
        #expect(RoundKey.now(hasWords: true, isLoading: true, isListening: false, isUnderWay: false) == .rest)
        #expect(RoundKey.now(hasWords: false, isLoading: false, isListening: true, isUnderWay: true) == .send)
    }

    @Test("times are short")
    func times() {
        #expect([4, 80, 3720].map(ChatTime.said) == ["4 sn", "1 dk 20 sn", "1 sa 2 dk"])
    }

    @Test("the light over a live row takes twelve steps and rests")
    func shimmer() {
        let moments = Array(ShimmerBeat().entries(from: Date(timeIntervalSinceReferenceDate: 0), mode: .normal).prefix(27)).map(\.timeIntervalSinceReferenceDate)
        #expect(moments == moments.sorted() && abs(moments[13] - 2.8) < 0.001 && abs(moments[26] - 5.6) < 0.001, "\(moments)")
        #expect(moments.prefix(14).map(ShimmerBeat.step) == Array(0...12) + [0])
    }
}
