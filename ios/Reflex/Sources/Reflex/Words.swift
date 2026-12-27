import Foundation

/// A word as it was said, and as it is compared: without capitals, accents and what follows an apostrophe.
struct Word: Equatable {
    let said: String
    let plain: String
    /// The case ending after an apostrophe, as in 7'ye or Oulu'da.
    let ending: String?
}

/// Splits a sentence. Points and commas go, except inside a time such as 15.30.
func words(in sentence: String) -> [Word] {
    sentence.split(whereSeparator: \.isWhitespace).compactMap { piece in
        let said = piece.trimmingCharacters(in: CharacterSet(charactersIn: ".,!?;:…\"“”()"))
        guard !said.isEmpty else { return nil }
        // speech recognition writes "7ye" as well as "7'ye"
        if let end = said.firstIndex(where: \.isLetter), end > said.startIndex, said[..<end].allSatisfy({ $0.isNumber || ".:".contains($0) }) {
            return Word(said: said, plain: String(said[..<end]), ending: plain(String(said[end...])))
        }
        let parts = said.split(maxSplits: 1, omittingEmptySubsequences: false) { "'’‘`".contains($0) }
        let ending = parts.count == 2 ? plain(String(parts[1])) : nil
        return Word(said: said, plain: plain(String(parts[0])), ending: ending)
    }
}

/// One spelling for everything that sounds the same to somebody who types without Turkish letters.
func plain(_ text: String) -> String {
    let same: [Character: Character] = ["ı": "i", "ş": "s", "ç": "c", "ğ": "g", "ö": "o", "ü": "u", "â": "a", "î": "i", "û": "u"]
    return String(text.lowercased(with: Locale(identifier: "tr_TR")).map { same[$0] ?? $0 })
}

/// Numbers in words or digits, with or without a case ending.
enum Number {
    private static let ones = ["sifir": 0, "bir": 1, "iki": 2, "uc": 3, "dort": 4, "dord": 4, "bes": 5, "alti": 6, "yedi": 7, "sekiz": 8, "dokuz": 9]
    private static let tens = ["on": 10, "yirmi": 20, "otuz": 30, "kirk": 40, "elli": 50]
    private static let endings = ["unda", "unde", "sinda", "sinde", "inde", "nda", "nde", "ye", "ya", "e", "a", "de", "da", "te", "ta", "yi", "yu", "i", "u"]

    struct Match: Equatable {
        let value: Int
        /// Nil for a bare number.
        let ending: String?
        let length: Int
    }

    /// The number that begins at `start`: "on iki", "yirmi üçte", "7'ye", "45".
    static func at(_ start: Int, in words: [Word]) -> Match? {
        guard start < words.count else { return nil }
        let word = words[start]
        if let value = Int(word.plain) { return Match(value: value, ending: word.ending, length: 1) }
        if let ten = tens[word.plain], word.ending == nil, start + 1 < words.count, let one = inflected(words[start + 1], from: ones), one.value > 0 {
            return Match(value: ten + one.value, ending: one.ending, length: 2)
        }
        return (inflected(word, from: ones) ?? inflected(word, from: tens)).map { Match(value: $0.value, ending: $0.ending, length: 1) }
    }

    private static func inflected(_ word: Word, from names: [String: Int]) -> (value: Int, ending: String?)? {
        if let value = names[word.plain] { return (value, word.ending) }
        guard word.ending == nil else { return nil }
        for ending in endings where word.plain.hasSuffix(ending) {
            if let value = names[String(word.plain.dropLast(ending.count))] { return (value, ending) }
        }
        return nil
    }
}
