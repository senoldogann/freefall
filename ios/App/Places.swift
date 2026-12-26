import CoreLocation
import MapKit
import Reflex

/// Where the owner is, or a place he names.
@MainActor
final class Places: NSObject, CLLocationManagerDelegate {
    struct Place {
        let location: CLLocation
        /// Nil for where the owner is.
        let name: String?
    }

    private let manager = CLLocationManager()
    private var asking: CheckedContinuation<Void, Never>?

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
        await ask()
        guard [.authorizedWhenInUse, .authorizedAlways].contains(manager.authorizationStatus), manager.accuracyAuthorization == .fullAccuracy else { throw Hands.Failure.notAllowed(.place) }
        let here = try await exactLocation()
        let request = MKLocalSearch.Request(naturalLanguageQuery: word, region: MKCoordinateRegion(center: here.coordinate, latitudinalMeters: Self.around, longitudinalMeters: Self.around))
        request.resultTypes = .pointOfInterest
        do {
            let found = try await MKLocalSearch(request: request).start().mapItems
            let places = found.compactMap { item in item.name.map { NearbyPlace(name: $0, street: Self.street(of: item), distance: item.location.distance(from: here)) } }
            return Nearby.answer(places, word: word)
        } catch MKError.placemarkNotFound {
            return Nearby.answer([], word: word)
        }
    }

    /// Meters. Apple takes this as a hint only.
    private static let around = 6_000.0
    private nonisolated static let exact = 100.0
    private nonisolated static let fresh = Duration.seconds(60)
    private nonisolated static let timeToFind = Duration.seconds(10)

    /// "Mannerheimintie 14, Helsinki" without the town, which he knows.
    private static func street(of item: MKMapItem) -> String? {
        item.address.flatMap { ($0.shortAddress ?? $0.fullAddress).split(whereSeparator: { ",\n".contains($0) }).first.map(String.init) }.flatMap { $0 == item.name ? nil : $0 }
    }

    private nonisolated static func isGoodEnough(_ location: CLLocation) -> Bool {
        (0...exact).contains(location.horizontalAccuracy) && -location.timestamp.timeIntervalSinceNow < fresh / .seconds(1)
    }

    /// Where he is, well enough to say how far he has to walk.
    private func exactLocation() async throws -> CLLocation {
        if let known = manager.location, Self.isGoodEnough(known) { return known }
        return try await withThrowingTaskGroup(of: CLLocation.self) { group in
            group.addTask {
                for try await update in CLLocationUpdate.liveUpdates() {
                    if let location = update.location, Self.isGoodEnough(location) { return location }
                    if update.authorizationDenied { throw Hands.Failure.notAllowed(.place) }
                }
                throw Hands.Failure.noPlace
            }
            group.addTask {
                try await Task.sleep(for: Self.timeToFind)
                throw Hands.Failure.noPlace
            }
            defer { group.cancelAll() }
            guard let location = try await group.next() else { throw Hands.Failure.noPlace }
            return location
        }
    }

    func ask() async {
        guard manager.authorizationStatus == .notDetermined else { return }
        await withCheckedContinuation { continuation in
            asking = continuation
            manager.requestWhenInUseAuthorization()
        }
    }

    nonisolated func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        let isDecided = manager.authorizationStatus != .notDetermined
        MainActor.assumeIsolated {
            guard isDecided else { return }
            asking?.resume()
            asking = nil
        }
    }
}
