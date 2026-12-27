import Foundation

/// A place that was found, and how far it is as the crow flies.
public struct NearbyPlace: Equatable, Sendable {
    public let name: String
    public let street: String?
    public let distance: Double

    public init(name: String, street: String?, distance: Double) {
        self.name = name
        self.street = street
        self.distance = distance
    }
}

/// What to say about the places around the owner.
public enum Nearby {
    /// Apple also finds places in other countries by their name, whatever region it is told (2,700 km away on 2026-12-26).
    private static let farthest = 30_000.0
    private static let mostOthers = 2

    /// Those he is told of, the nearest first. A chain with two doors is one of them.
    public static func told(_ places: [NearbyPlace]) -> [NearbyPlace] {
        let near = places.filter { $0.distance <= farthest }.sorted { $0.distance < $1.distance }
        return Array(near.reduce(into: [NearbyPlace]()) { told, place in if !told.contains(where: { $0.name == place.name }) { told.append(place) } }.prefix(1 + mostOthers))
    }

    public static func answer(_ places: [NearbyPlace], word: String) -> String {
        let told = told(places)
        guard let first = told.first else { return "Yakınlarda \(word) bulamadım." }
        let others = told.dropFirst()
        let nearest = "En yakını \(first.name), \(distance(first.distance))\(first.street.map { ", \($0)" } ?? "")."
        return others.isEmpty ? nearest : "\(nearest) Diğerleri: \(others.map { "\($0.name), \(distance($0.distance))" }.joined(separator: "; "))."
    }

    static func distance(_ meters: Double) -> String {
        let tens = Int((meters / 10).rounded()) * 10
        if tens < 1_000 { return "\(max(tens, 10)) metre" }
        return "\(String(format: "%.1f", meters / 1_000).replacingOccurrences(of: ".0", with: "").replacingOccurrences(of: ".", with: ",")) kilometre"
    }
}

/// The closed list of kinds of place that the parser can ask the phone for by word alone, and the words that mean each one.
/// The Mac's model is free to ask for any kind; this list belongs only to the parser.
enum NearbyKinds {
    static let all: [(word: String, aliases: [String])] = [
        ("eczane", []),
        ("hastane", []),
        ("sağlık ocağı", []),
        ("banka", []),
        ("bankamatik", ["atm"]),
        ("market", ["süpermarket", "süper market"]),
        ("bakkal", []),
        ("kafe", []),
        ("lokanta", ["restoran"]),
        ("pastane", []),
        ("fırın", []),
        ("otopark", []),
        ("benzinlik", ["benzinci", "benzin istasyonu", "petrol istasyonu", "akaryakıt istasyonu"]),
        ("otobüs durağı", []),
        ("durak", []),
        ("taksi durağı", []),
        ("metro", []),
        ("metro istasyonu", []),
        ("tren istasyonu", []),
        ("otogar", []),
        ("havaalanı", []),
        ("polis merkezi", ["karakol"]),
        ("itfaiye", []),
        ("cami", []),
        ("okul", []),
        ("üniversite", []),
        ("kütüphane", []),
        ("spor salonu", []),
        ("kuaför", []),
        ("berber", []),
        ("otel", []),
        ("sinema", []),
        ("tiyatro", []),
        ("alışveriş merkezi", ["avm"]),
        ("park", []),
        ("veteriner", []),
    ]

    /// What the phone searches for when the parser emits a near order.
    static let words: [String] = all.map(\.word)

    /// "en yakın eczane nerede", "yakındaki market var mı". Nil when the kind of place is not in the list or the sentence asks
    /// something else about it.
    static func order(_ all: [Word]) -> String? {
        let plain = all.map(\.plain)
        guard let marker = marker(in: plain) else { return nil }
        let found = forms.flatMap { form in matching(form, in: all, plain: plain) }
        var after = found.filter { $0.start >= marker.upperBound }
        if after.isEmpty { after = found }
        guard let chosen = after.max(by: { one, other in
            if one.length != other.length { return one.length < other.length }
            return one.start < other.start
        }) else { return nil }
        for at in all.indices where !marker.contains(at) && !chosen.range.contains(at) {
            let word = plain[at]
            // the same place with another name after the marker: "benzinlik yani akaryakıt istasyonu"
            let namesAPlace = found.contains { $0.range.contains(at) && $0.word == chosen.word }
            // Any other word before or after the marker means the sentence is about something else, such as a place to start from or a route.
            guard frame.contains(word) || namesAPlace else { return nil }
        }
        return chosen.word
    }

    private struct Form { let word: String; let tokens: [String] }
    private struct Match { let word: String; let start: Int; let length: Int; var range: Range<Int> { start..<(start + length) } }

    private static let forms: [Form] = all.flatMap { entry in
        ([entry.word] + entry.aliases).map { Form(word: entry.word, tokens: plain($0).split(separator: " ").map(String.init)) }
    }

    private static func matching(_ form: Form, in all: [Word], plain: [String]) -> [Match] {
        let count = form.tokens.count
        guard count > 0, all.count >= count else { return [] }
        return (0...(all.count - count)).compactMap { start in
            guard (0..<(count - 1)).allSatisfy({ plain[start + $0] == form.tokens[$0] }), ended(plain[start + count - 1], like: form.tokens[count - 1]) else { return nil }
            return Match(word: form.word, start: start, length: count)
        }
    }

    /// A case ending after a place word: "eczane", "eczaneyi", "eczaneleri", "durağa".
    private static let endings = [
        "", "a", "e", "i", "u", "ya", "ye", "yi", "yu", "y", "na", "ne", "ni", "nu", "in", "un", "nin", "nun",
        "de", "da", "te", "ta", "den", "dan", "ten", "tan", "la", "le", "yla", "yle",
        "lar", "ler", "lari", "leri", "lara", "lere", "larin", "lerin", "larda", "lerde", "lardan", "lerden",
        "larini", "lerini", "larindan", "lerinden", "lardaki", "lerdeki", "larindaki", "lerindeki",
        "si", "su", "sini", "sina", "sinde", "sindeki", "sundaki", "ndaki", "ndeki", "ndakiler", "ndekiler", "daki", "deki", "taki", "teki",
    ]

    private static func ended(_ word: String, like stem: String) -> Bool {
        // durak -> durağa, kitap -> kitaba, kanat -> kanada
        let soft: [Character: Character] = ["k": "g", "p": "b", "t": "d"]
        let softened = stem.last.flatMap { soft[$0] }.map { String(stem.dropLast()) + String($0) } ?? stem
        return [stem, softened].contains { stem in endings.contains { word == stem + $0 } }
    }

    /// Whether a word is one of the kinds of place in this list, with any case ending.
    static func isKind(_ word: Word) -> Bool {
        forms.contains { form in
            guard form.tokens.count == 1 else { return false }
            return ended(word.plain, like: form.tokens[0])
        }
    }

    private static let frame: Set<String> = [
        "pardon", "yani", "yok", "degil", "ben", "su", "an", "bir", "bi", "tane",
        "nerede", "neredeydi", "nerde", "neresi", "neresinde", "hangisi", "hangi",
        "kac", "metre", "km", "kilometre", "mesafe", "ne", "kadar", "var", "uzak", "uzakta", "yakin",
        "mi", "mu", "miyim", "misin", "musun", "bakabilir", "bulur", "bulabilir", "bulunur", "goster", "sayar", "bilir", "ariyorum", "lazim", "gerek",
        "etrafta", "hemen", "olur",
    ]

    private static func marker(in plain: [String]) -> Range<Int>? {
        for at in plain.indices {
            if plain[at] == "en", at + 1 < plain.count, plain[at + 1].hasPrefix("yakin") { return at..<(at + 2) }
            if nearWords.contains(where: { plain[at] == $0 || plain[at].hasPrefix($0) }) { return at..<(at + 1) }
            if ["nerede", "neresi", "nerde"].contains(plain[at]) { return at..<(at + 1) }
        }
        return nil
    }

    private static let nearWords = [
        "yakinda", "yakindaki", "yakindakiler", "yakinimda", "yakinimdaki", "yakinimdakiler", "yakininda", "yakinindaki", "yakinindakiler",
        "civarinda", "civarindaki", "civarimda", "civarimdaki", "cevremde", "cevremdeki", "cevresinde", "cevresindeki", "etrafta", "etraftaki", "etrafimda", "etraflarinda",
    ]
}
