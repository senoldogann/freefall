import Foundation
import Testing

@testable import Looks

/// What a plain answer is made of, put together without a plan: dots that end nothing, times with and without an ending, quotations,
/// other digits and signs, and line ends of every kind. The same every time.
private enum Texts {
    private static let pieces = [
        "Dr.", "Prof.", "Doç.", "Av.", "Sn.", "M.", "T.C.", "A.Ş.", "vb.", "vs.", "No:", "No.", "no", "Saat", "saat", "xsaat", "Ano", "12.", "9.", "2.", "1)", "3", "(", ")", "\"", "“", "”", "«", "»",
        "55\"", "-", "–", "—", "+", "−4°", "- 120", "%40", "₺250", "$ 5", "€12,50", "£3", "yüzde 40", "Yüzde 3,5", ".", "!", "?", "…", ",", ";", ":", "•", "*", "\n", "\r\n", "\u{2028}", "\u{85}",
        "\t", "\u{A0}", "09.30'da", "13.00’te", "08:15'te", "14.30", "07.00'ye", "09.00 - 18.00", "29 Aralık'ta", "3 Ocak Cumartesi günü", "1 Ocak 2027 Cuma", "yarın", "Yarın", "her gün", "Her akşam",
        "hafta içi her gün", "hafta sonu", "Bugün", "Dün", "sabah", "Akşam", "öğlen", "Öğlen", "O\u{308}g\u{306}len", "C\u{327}arşamba", "gece", "Pazartesi", "Salı", "Perşembe", "Cuma", "Pazar günü",
        "2 kg", "350 metre", "1,2 km uzakta", "4°", "-1 derece", "2.100 TL", "12.000–15.000 lira", "5 - 10°", "1,5 su bardağı", "2 yemek kaşığı", "25 dakika", "2 saat 40 dakika", "24 ay", "38 puan",
        "½", "Yarım", "٣ kg", "１２ TL", "²", "Ⅻ", "1\u{20E3}", "\u{600}5", "5\u{301}", "'\u{301}da", "\u{301}", "👨‍👩‍👧", "🇹🇷", "iOS", "27.2", "Ayşe", "Can", "Eczanesi", "Merkez", "diş", "hekimi", "sonra",
        "önce", "kadar", "ve", "açık", "kurulu", "Alarmın", "trafik", "yağmurlu", "için", "mı?", "a.m.", "p.m.", "Mr.", "St.", "e.g.", "No", "at", "At", "on", "today", "Tomorrow morning", "tonight",
        "Yesterday", "every day", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "January 5", "February 2", "March 3", "April 4", "May 5", "June 6", "July 7",
        "August 8", "September 9", "October 10", "November 11", "December 12", "8 PM", "9:30 a.m.", "17:45", "1,200 dollars", "3 miles away", "72°F", "40%", "2 cups", "1 hour 20 minutes", "until",
        "later", "left",
    ]

    static let edges = [
        "", " ", "\n\n", "a", "1", ".", ". A", "Dr. A", "Saat 9. Sonra", "xsaat 9. Sonra", "Ssaat 12. Sonra", "saat\n9. Sonra", "a\nb saat 9. Sonra", "a b saat 9. Sonra", "No: 12. Sonra",
        "No:\u{A0}12. Sonra", "(Dr. Ali) geldi. Sonra", "“M. Kemal” dedi. Sonra", "Ali'nin 3. katı. 4. Levent. Son.", "09.30’da diş hekimi, 13.00'te yemek.",
        String(repeating: "Dr. Ayşe ve Prof. Dr. Can ile ", count: 12) + "görüşeceksin.",
    ]

    /// Every end of a line that a dot of a pattern does not pass.
    private static let lineEnds = ["\n", "\r", "\r\n", "\u{0B}", "\u{0C}", "\u{85}", "\u{2028}", "\u{2029}"]
        .flatMap { ["a\($0)b saat 9. Sonra", "a\($0)saat 9. Sonra", "a b\($0)c d e f g h No: 12. Sonra"] }

    static let all: [String] = {
        var seed: UInt64 = 2027
        func next(_ limit: Int) -> Int {
            seed = seed &* 6_364_136_223_846_793_005 &+ 1
            return Int((seed >> 33) % UInt64(limit))
        }
        let made = (0..<1600).map { _ in (0..<(1 + next(14))).map { _ in pieces[next(pieces.count)] + (next(6) == 0 ? "" : " ") }.joined() }
        return Said.all + edges + lineEnds + made
    }()
}

/// `whole` as it was: every pattern tried on every text.
private func wholeAsBefore(_ text: String) -> Measure? {
    if Language.now == .english {
        for (kind, pattern) in Measure.englishUnits {
            if let match = text.wholeMatch(of: pattern) { return Measure(kind: kind, before: "", number: String(match.1), after: String(match.2)) }
        }
        if let match = Measure.englishPortion.wholeMatch(text) { return Measure(kind: .amount, before: "", number: String(match.1), after: "") }
        guard let match = text.wholeMatch(of: Measure.englishClock), match.3 != nil || match.2.contains(":") else { return nil }
        return Measure(kind: .time, before: (match.1 ?? "").trimmingCharacters(in: .whitespaces), number: String(match.2), after: String(match.3 ?? ""))
    }
    for (kind, pattern) in Measure.units {
        if let match = text.wholeMatch(of: pattern) { return Measure(kind: kind, before: "", number: String(match.1), after: String(match.2)) }
    }
    if let match = text.wholeMatch(of: Measure.portion) { return Measure(kind: .amount, before: "", number: String(match.1), after: "") }
    if let match = text.wholeMatch(of: Measure.percent) { return Measure(kind: .amount, before: String(match.1), number: String(match.2), after: "") }
    if let match = text.wholeMatch(of: Measure.clock) { return Measure(kind: .time, before: (match.1 ?? "").trimmingCharacters(in: .whitespaces), number: String(match.2), after: String(match.3 ?? "")) }
    if let match = text.wholeMatch(of: Measure.day) { return Measure(kind: .day, before: "", number: String(match.1), after: String(match.2)) }
    return nil
}

/// What was done the long way, to be quick now: the answer has to be the same for every text.
@Suite("A plain answer is read as before")
struct AnswerAsBeforeTests {
    @Test("the word before a point and a numbered name are found as from the start of the sentence")
    func backwards() {
        var named = 0
        for text in Texts.all {
            // a sentence may begin anywhere in a line, so it is asked from several places
            let starts = [text.startIndex] + text.indices.filter { text[$0].isWhitespace }.prefix(3)
            for start in starts {
                let sentence = text[start...]
                for index in sentence.indices where ".!?…:".contains(sentence[index]) || sentence.index(after: index) == sentence.endIndex {
                    let words = sentence[..<index].split(whereSeparator: { $0.isWhitespace || "(\"“".contains($0) })
                    #expect(Prose.word(before: index, in: sentence) == words.last.map(String.init) ?? "", "\(String(reflecting: String(sentence[..<index])))")
                    let isNamed = sentence[..<index].wholeMatch(of: /(?:.*\s)?(?:[Nn]o[:.]?|[Ss]aat)\s?\d{1,2}/) != nil
                    #expect(Prose.isNamed(before: index, in: sentence) == isNamed, "\(String(reflecting: String(sentence[..<index])))")
                    if isNamed { named += 1 }
                }
            }
        }
        #expect(named > 30)
    }

    @Test("a measure is found in the same words", arguments: [Language.turkish, .english])
    func measures(language: Language) {
        Language.$rehearsed.withValue(language) {
            var found = Set<Measure>()
            for text in Texts.all {
                let words = text.split(separator: " ").map(String.init)
                let groups = words.indices.flatMap { start in (start..<min(start + 6, words.count)).map { words[start...$0].joined(separator: " ") } }
                for group in groups + Prose.parts(of: text, at: [",", ";", ":"]) + [text] {
                    let before = wholeAsBefore(group)
                    #expect(Measure.whole(group) == before, "\(String(reflecting: group))")
                    if let before { found.insert(before) }
                }
                expectSameEnds(of: text)
            }
            // or the texts would prove nothing
            #expect(Set(found.map(\.kind)).count >= 4 && found.count > 100)
            for measure in found {
                let bare = { (text: String) in text.replacing(/['’]\p{L}+$/, with: "") }
                #expect(measure.bare == Measure(kind: measure.kind, before: bare(measure.before), number: measure.number, after: bare(measure.after)))
            }
        }
    }

    @Test("an ending is taken off a measure as before")
    func bare() {
        for text in Texts.all {
            let bare = text.replacing(/['’]\p{L}+$/, with: "")
            let measure = Measure(kind: .time, before: text, number: "1", after: text).bare
            #expect(measure.before == bare && measure.after == bare, "\(String(reflecting: text))")
        }
    }

    /// Every digit and every letter that may come first, also those that nobody thinks of.
    @Test("no first letter is passed over", arguments: [Language.turkish, .english])
    func firstLetters(language: Language) {
        Language.$rehearsed.withValue(language) {
            for value: UInt32 in 0...0x1FBFF {
                guard let scalar = Unicode.Scalar(value), value < 0x2300 || scalar.properties.numericType != nil else { continue }
                for text in ["\(scalar) kg", "\(scalar)5 TL", "\(scalar) 5", "5\(scalar) TL", "\(scalar)aat 09.00", "\(scalar)", "\(scalar).30"] {
                    #expect(Measure.whole(text) == wholeAsBefore(text), "\(value) \(String(reflecting: text))")
                }
            }
            // a letter or a sign with a mark on it is another one
            for first in "-−–+%₺€$£SsHhBbYyDdAaÖöGgPpÇçCcOoTtEeMWFJN5" {
                for text in ["\(first)\u{301} 09.00", "\(first)\u{301}5 kg", "\(first)\u{301}5 TL", "\(first)\u{301}üzde 5", "\(first)\u{301}aat 9:00"] {
                    #expect(Measure.whole(text) == wholeAsBefore(text), "\(String(reflecting: text))")
                }
            }
        }
    }

    @Test("every word for a day may begin a time, small and capital")
    func days() {
        let both = { (words: [String]) in words.flatMap { [$0, $0.prefix(1).uppercased() + $0.dropFirst()] } }
        for word in both([
            "saat", "her gün", "her sabah", "her akşam", "hafta içi", "hafta içi her gün", "hafta sonu", "hafta sonları", "bugün", "yarın", "dün", "sabah", "akşam", "öğlen", "gece", "pazartesi", "salı",
            "çarşamba", "perşembe", "cumartesi günü", "cuma", "pazar",
        ]) + ["3 Ocak'ta", "O\u{308}ğlen", "C\u{327}arşamba"] {
            #expect(Measure.whole("\(word) 09.00")?.kind == .time, "\(word)")
        }
        Language.$rehearsed.withValue(.english) {
            for word in both(["at", "on", "today", "tomorrow", "tomorrow morning", "tonight", "yesterday", "every day"]) + [
                "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "January 1", "February 1", "March 1", "April 1", "May 1", "June 1", "July 1", "August 1", "September 1",
                "October 1", "November 1", "December 1",
            ] {
                #expect(Measure.whole("\(word) 9:00")?.kind == .time, "\(word)")
            }
        }
    }

    private func expectSameEnds(of text: String) {
        let words = text.split(separator: " ")
        var leading: (measure: Measure, rest: String)?
        for count in stride(from: min(words.count, 6), through: 1, by: -1) {
            guard let measure = wholeAsBefore(words[..<count].joined(separator: " ")) else { continue }
            let isBound = words.count > count && (Language.now == .turkish ? Measure.bound : Measure.englishBound).contains(words[count].trimmingCharacters(in: .punctuationCharacters))
            if !isBound { leading = (measure, words[count...].joined(separator: " ")) }
            break
        }
        let found = Measure.leading(text)
        #expect(found?.measure == leading?.measure && found?.rest == leading?.rest, "\(String(reflecting: text))")
        let start = words.indices.dropFirst().first { wholeAsBefore(words[$0...].joined(separator: " ")) != nil }
        let ending = Measure.ending(text)
        #expect(ending?.before == start.map { words[..<$0].joined(separator: " ") }, "\(String(reflecting: text))")
        #expect(ending?.measure == start.flatMap { wholeAsBefore(words[$0...].joined(separator: " ")) })
    }

    @Test("answers that are read at the same time come out as one after the other")
    func together() async {
        let texts = Array(Texts.all.prefix(200))
        let alone = texts.map { Answer($0, to: "Akşam yağmurlu mu, alarmım kurulu mu?") }
        await withTaskGroup(of: Void.self) { group in
            for _ in 0..<8 {
                group.addTask { #expect(texts.map { Answer($0, to: "Akşam yağmurlu mu, alarmım kurulu mu?") } == alone) }
            }
        }
    }
}
