import CoreLocation
import MapKit
import Looks
import Reflex

/// Where the owner is, or a place he names.
@MainActor
final class Places: NSObject, CLLocationManagerDelegate {
    struct Place {
        let location: CLLocation
        /// Nil for where the owner is.
        let name: String?
    }

    /// What was nearest the last time, and what he was told of it.
    private(set) var found: (answer: String, items: [MKMapItem])?
    /// Counts the questions: a slow answer to an earlier one must not take the place of a later one.
    private var question = 0

    private let manager = CLLocationManager()
    private var asking: [CheckedContinuation<Void, Never>] = []

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyKilometer
    }

    /// The last known place is good enough for the weather, and it is there at once.
    func find(_ name: String?) async throws -> Place {
        guard let name else {
            if let known = manager.location { return Place(location: known, name: nil) }
            for try await update in CLLocationUpdate.liveUpdates() {
                if let location = update.location { return Place(location: location, name: nil) }
                if update.authorizationDenied || update.locationUnavailable { break }
            }
            throw Hands.Failure.notAllowed(.place)
        }
        guard let found = try await MKGeocodingRequest(addressString: name)?.mapItems.first else { throw Hands.Failure.noPlace }
        return Place(location: found.location, name: name)
    }

    /// What is nearest around him. It is asked for by the word alone: with "en yakın" before it Apple looks for a name.
    func near(_ word: String) async throws -> String {
        question += 1
        found = nil
        let own = question
        // behind other apps iOS shows no question, and nobody would ever answer it
        if UIApplication.shared.applicationState == .active { await ask() }
        guard [.authorizedWhenInUse, .authorizedAlways].contains(manager.authorizationStatus) else { throw Hands.Failure.notAllowed(.place) }
        guard manager.accuracyAuthorization == .fullAccuracy else { throw Hands.Failure.onlyRoughly }
        let here = try await exactLocation()
        let request = MKLocalSearch.Request(naturalLanguageQuery: word, region: MKCoordinateRegion(center: here.coordinate, latitudinalMeters: Self.around, longitudinalMeters: Self.around))
        request.resultTypes = .pointOfInterest
        let search = MKLocalSearch(request: request)
        let limit = Task {
            try await Task.sleep(for: Self.timeToSearch)
            search.cancel()
        }
        defer { limit.cancel() }
        do {
            let items = try await search.start().mapItems.filter { $0.name != nil }
            let places = items.map { NearbyPlace(name: $0.name ?? "", street: Self.street(of: $0), distance: $0.location.distance(from: here)) }
            let told = Nearby.told(places)
            let answer = Self.answer(told, word: word)
            if own == question, !told.isEmpty { found = (answer, told.compactMap { place in zip(places, items).first { $0.0 == place }?.1 }) }
            return answer
        } catch MKError.placemarkNotFound {
            return Self.answer([], word: word)
        }
    }

    /// `told`: the nearest first, as `Nearby` has chosen them.
    private static func answer(_ told: [NearbyPlace], word: String) -> String {
        guard Language.now == .english else { return Nearby.answer(told, word: word) }
        guard let first = told.first else { return "I couldn't find \(word) nearby." }
        let distance = { (place: NearbyPlace) in Measurement(value: place.distance, unit: UnitLength.meters).formatted(.measurement(width: .wide, usage: .road).locale(Language.now.locale)) }
        let nearest = "The nearest is \(first.name), \(distance(first))\(first.street.map { ", \($0)" } ?? "")."
        let others = told.dropFirst().map { "\($0.name), \(distance($0))" }
        return others.isEmpty ? nearest : "\(nearest) Others: \(others.joined(separator: "; "))."
    }

    /// Meters. Apple takes this as a hint only.
    private static let around = 6_000.0
    /// Meters. Indoors there is often nothing better than the second.
    private static let exact = 100.0
    private static let useful = 500.0
    private static let fresh = Duration.seconds(60)
    /// Both together are less than the Mac waits (`NEAR_PATIENCE` in `mac/src/agent/errand.rs`).
    private static let timeToFind = Duration.seconds(5)
    private static let timeToSearch = Duration.seconds(6)

    /// "Mannerheimintie 14, Helsinki" without the town, which he knows.
    private static func street(of item: MKMapItem) -> String? {
        item.address.flatMap { ($0.shortAddress ?? $0.fullAddress).split(whereSeparator: { ",\n".contains($0) }).first.map(String.init) }.flatMap { $0 == item.name ? nil : $0 }
    }

    private static func isWithin(_ meters: Double, _ location: CLLocation) -> Bool {
        (0...meters).contains(location.horizontalAccuracy) && -location.timestamp.timeIntervalSinceNow < fresh / .seconds(1)
    }

    /// Where he is, well enough to say how far he has to walk: at once if it is known, else the best that comes within a few seconds.
    private func exactLocation() async throws -> CLLocation {
        if let known = manager.location, Self.isWithin(Self.exact, known) { return known }
        let looking = Task { () throws -> CLLocation? in
            var best: CLLocation?
            do {
                for try await update in CLLocationUpdate.liveUpdates() {
                    if update.authorizationDenied || update.authorizationDeniedGlobally || update.authorizationRestricted { throw Hands.Failure.notAllowed(.place) }
                    if update.insufficientlyInUse { throw Hands.Failure.notInUse }
                    guard let location = update.location, Self.isWithin(Self.useful, location) else { continue }
                    if Self.isWithin(Self.exact, location) { return location }
                    if best.map({ location.horizontalAccuracy < $0.horizontalAccuracy }) ?? true { best = location }
                }
            } catch is CancellationError {}
            return best
        }
        let limit = Task {
            try await Task.sleep(for: Self.timeToFind)
            looking.cancel()
        }
        defer { limit.cancel() }
        guard let found = try await looking.value else { throw Hands.Failure.noPlace }
        return found
    }

    func ask() async {
        guard manager.authorizationStatus == .notDetermined else { return }
        await withCheckedContinuation { continuation in
            asking.append(continuation)
            manager.requestWhenInUseAuthorization()
        }
    }

    nonisolated func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        let isDecided = manager.authorizationStatus != .notDetermined
        MainActor.assumeIsolated {
            guard isDecided else { return }
            asking.forEach { $0.resume() }
            asking = []
        }
    }
}
