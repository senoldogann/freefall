import CoreLocation
import MapKit
// what MapKit finds for a Turkish word in the middle of a Finnish city, and for the kind of place that the word means
let cities = [("Helsinki", 60.1699, 24.9384), ("Tampere", 61.4978, 23.7610)]
let words: [(String, MKPointOfInterestCategory?)] = [("eczane", .pharmacy), ("market", .foodMarket), ("benzinlik", .gasStation), ("bankamatik", .atm), ("kahveci", .cafe), ("restoran", .restaurant), ("hastane", .hospital), ("otopark", .parking), ("berber", nil), ("postane", .postOffice), ("spor salonu", .fitnessCenter), ("çiçekçi", nil)]
func top(_ request: MKLocalSearch.Request, from here: CLLocation) async -> String {
    let start = Date.now
    request.region = MKCoordinateRegion(center: here.coordinate, latitudinalMeters: 6000, longitudinalMeters: 6000)
    do {
        let items = try await MKLocalSearch(request: request).start().mapItems.map { ($0.name ?? "?", $0.location.distance(from: here), $0.pointOfInterestCategory?.rawValue.replacingOccurrences(of: "MKPOICategory", with: "") ?? "-") }.sorted { $0.1 < $1.1 }.prefix(3)
        return items.map { "\($0.0) [\($0.2)] \(Int($0.1)) m" }.joined(separator: "; ") + String(format: "  %.2f s", Date.now.timeIntervalSince(start))
    } catch { return "nothing (\((error as NSError).code))" }
}
for (city, latitude, longitude) in cities {
    let here = CLLocation(latitude: latitude, longitude: longitude)
    for (word, kind) in words {
        let asked = MKLocalSearch.Request(); asked.naturalLanguageQuery = word; asked.resultTypes = .pointOfInterest
        print("\(city) \(word)\n   word: \(await top(asked, from: here))")
        if let kind {
            let around = MKLocalPointsOfInterestRequest(center: here.coordinate, radius: 3000); around.pointOfInterestFilter = MKPointOfInterestFilter(including: [kind])
            let found = (try? await MKLocalSearch(request: around).start().mapItems.map { ($0.name ?? "?", $0.location.distance(from: here)) }.sorted { $0.1 < $1.1 }.prefix(3)) ?? []
            print("   kind: \(found.map { "\($0.0) \(Int($0.1)) m" }.joined(separator: "; "))")
        }
    }
}
