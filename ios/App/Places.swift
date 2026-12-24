import CoreLocation
import MapKit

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
