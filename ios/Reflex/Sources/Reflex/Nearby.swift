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

    public static func answer(_ places: [NearbyPlace], word: String) -> String {
        let near = places.filter { $0.distance <= farthest }.sorted { $0.distance < $1.distance }
        guard let first = near.first else { return "Yakınlarda \(word) bulamadım." }
        // a chain with two doors is one answer
        let others = near.dropFirst().reduce(into: [NearbyPlace]()) { found, place in if place.name != first.name, !found.contains(where: { $0.name == place.name }) { found.append(place) } }.prefix(mostOthers)
        let nearest = "En yakını \(first.name), \(distance(first.distance))\(first.street.map { ", \($0)" } ?? "")."
        return others.isEmpty ? nearest : "\(nearest) Diğerleri: \(others.map { "\($0.name), \(distance($0.distance))" }.joined(separator: "; "))."
    }

    static func distance(_ meters: Double) -> String {
        let tens = Int((meters / 10).rounded()) * 10
        if tens < 1_000 { return "\(max(tens, 10)) metre" }
        return "\(String(format: "%.1f", meters / 1_000).replacingOccurrences(of: ".0", with: "").replacingOccurrences(of: ".", with: ",")) kilometre"
    }
}
