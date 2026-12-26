import Foundation

/// How the names in the owner's contacts are written, for a sentence in which they were written as they sound: he says "Yulia", and the
/// one he means is Julia. Nothing of it leaves the phone but the name he said.
public struct Spelling: Sendable, Equatable {
    /// The names whose Turkish spelling is another one, as he says them. Told these, the recognizer hears them better than told the names
    /// themselves: 6 instead of 4 of 18 with two voices on 2026-12-26, 1 without any.
    public let spoken: [String]
    /// By their sound. Where two are written differently and sound the same nobody knows whom he means.
    private let written: [String: String]

    public init(names: [String]) {
        let words = Set(names.flatMap { $0.split { !$0.isLetter }.map(String.init) }.filter { $0.count > 2 })
        written = Dictionary(grouping: words, by: Self.sound).compactMapValues { $0.count == 1 ? $0[0] : nil }
        spoken = words.map(Self.spoken).filter { !words.contains($0) }.sorted()
    }

    /// The same sentence with the names in it as his contacts write them.
    public func corrected(_ sentence: String) -> String {
        sentence.split(separator: " ", omittingEmptySubsequences: false).enumerated().map { at, piece in
            let name = piece.prefix(while: \.isLetter), rest = piece.dropFirst(name.count)
            let hasEnding = rest.first.map { "'’".contains($0) } ?? false
            // every sentence begins with a capital, so there it says nothing: "Yani" is a word, "Yani'yi" is Jani
            guard name.first?.isUppercase == true, at > 0 || hasEnding, let right = written[Self.sound(String(name))] else { return String(piece) }
            return right + rest
        }.joined(separator: " ")
    }

    /// As somebody writes it who knows only Turkish.
    private static func spoken(_ name: String) -> String {
        let same = ["j": "y", "w": "v", "q": "k", "x": "ks", "ä": "e", "å": "o"]
        let letters = name.lowercased(with: turkish).map { same[String($0)] ?? String($0) }.joined()
        let plain = [("ck", "k"), ("ph", "f"), ("th", "t")].reduce(letters) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
        return plain.prefix(1).uppercased(with: turkish) + plain.dropFirst()
    }

    /// The same for all that cannot be told apart by ear: nobody hears how often a letter is written.
    private static func sound(_ name: String) -> String {
        spoken(name).lowercased(with: turkish).reduce(into: "") { if $0.last != $1 { $0.append($1) } }
    }

    private static let turkish = Locale(identifier: "tr_TR")
}
