import CoreLocation
import Foundation
import Looks
import UIKit

/// Arriving at a place or leaving it, as a plan has it (`schedule::Edge`).
enum PlaceEdge: String, Codable, Sendable {
    case arrive, leave
}

/// What a plan of a place wants to hear of, as the Mac and the engine tell it.
struct Watched: Codable, Equatable, Sendable {
    let place: String
    let edge: PlaceEdge
}

/// He has arrived at a place or left it, and whoever keeps the plans has yet to hear it.
struct Arrival: Codable, Equatable, Sendable {
    let place: String
    let edge: PlaceEdge
    let at: Date
}

/// Where a place of his is. This stands on the phone and goes nowhere else.
struct Spot: Codable, Equatable, Sendable {
    let latitude: Double
    let longitude: Double

    /// Meters. Apple tells to count on about 200 before a crossing is reported.
    static let radius = 200.0

    var center: CLLocationCoordinate2D { CLLocationCoordinate2D(latitude: latitude, longitude: longitude) }

    init(latitude: Double, longitude: Double) { (self.latitude, self.longitude) = (latitude, longitude) }
    init(_ location: CLLocation) { self.init(latitude: location.coordinate.latitude, longitude: location.coordinate.longitude) }

    func holds(_ location: CLLocation) -> Bool { location.distance(from: CLLocation(latitude: latitude, longitude: longitude)) <= Self.radius }
}

/// On which side of the edge of a place he is, and since when.
struct Side: Codable, Equatable, Sendable {
    let isInside: Bool
    let since: Date

    /// A phone at the edge goes to and fro. So only who has been on one side for so long has really left it.
    static let settled: TimeInterval = 5 * 60

    /// What iOS says now, and whether that is an arrival or a leaving. Nil for `before` means that nobody knows where he was, and then it is neither.
    static func after(_ before: Side?, isInside: Bool, at now: Date) -> (side: Side, edge: PlaceEdge?) {
        guard let before else { return (Side(isInside: isInside, since: now), nil) }
        guard before.isInside != isInside else { return (before, nil) }
        let edge: PlaceEdge? = now.timeIntervalSince(before.since) >= settled ? (isInside ? .arrive : .leave) : nil
        return (Side(isInside: isInside, since: now), edge)
    }
}

extension Arrival {
    /// A Mac says of an older plan that it was too late, for so long as that is still worth telling (`schedule::TOO_OLD`).
    static let kept: TimeInterval = 2 * 24 * 60 * 60

    /// Those that are still to be said. Of one place and one way only the last counts.
    static func waiting(_ arrivals: [Arrival], adding new: Arrival?, at now: Date) -> [Arrival] {
        let others = arrivals.filter { old in new.map { old.place != $0.place || old.edge != $0.edge } ?? true }
        return (others + (new.map { [$0] } ?? [])).filter { now.timeIntervalSince($0.at) < kept }
    }
}

extension Watched {
    /// The places that somebody still needs watched.
    static func places(_ watched: [Watched]) -> Set<String> { Set(watched.map(\.place)) }

    /// How many plans need this place.
    static func count(of place: String, in watched: [Watched]) -> Int { watched.count { $0.place == place } }

    /// What the page of the plans says about when: a plan of a place that is not known does not happen. Nil for `known` means that the places cannot be read.
    static func when(_ when: String, of watch: Watched?, known: Set<String>?) -> String {
        guard let watch, let known, !known.contains(watch.place) else { return when }
        return "\(when) · \(said("Yeri bilinmiyor", "Place unknown"))"
    }
}

/// All that is kept about places, as it stands in the file.
struct KeptPlaces: Codable, Equatable, Sendable {
    var spots: [String: Spot] = [:]
    var sides: [String: Side] = [:]
    var waiting: [Arrival] = []

    mutating func forget(_ name: String) {
        spots[name] = nil
        sides[name] = nil
        waiting.removeAll { $0.place == name }
    }

    /// What iOS watches and should not: nobody needs it, or where it is was forgotten.
    func unwanted(_ monitored: [String], needed: Set<String>) -> [String] { monitored.filter { !needed.contains($0) || spots[$0] == nil } }

    /// iOS may still tell of a place that was forgotten. Nothing is written down about that one again.
    mutating func crossed(_ name: String, isInside: Bool, at date: Date, now: Date) -> PlaceEdge? {
        guard spots[name] != nil else { return nil }
        let (side, edge) = Side.after(sides[name], isInside: isInside, at: date)
        sides[name] = side
        if let edge { waiting = Arrival.waiting(waiting, adding: Arrival(place: name, edge: edge, at: date), at: now) }
        return edge
    }
}

/// Watches the places that plans need, and only as long as there is such a plan (research_notes/2026-12-30-places.md).
@MainActor
final class Arrivals {
    /// Why a place cannot be watched, or be remembered, in words for the owner.
    struct Refusal: Error, CustomStringConvertible {
        let description: String
    }

    /// Asks him yes or no. Nil: he did not answer.
    var ask: (Inquiry, ContinuousClock.Instant) async -> Bool? = { _, _ in nil }
    /// Somebody has arrived or left, and whoever keeps the plans is to hear it.
    var onArrival: () -> Void = {}
    var onNote: (String) -> Void = { _ in }
    /// How many plans need this place.
    var plansNeeding: (String) -> Int = { _ in 0 }

    private let places: Places
    private let manager = CLLocationManager()
    private let file = KeptFile<KeptPlaces>("places.json")
    /// Only tests put something in from outside.
    var kept = KeptPlaces()
    /// What was not read must not be written over.
    private var isUnread = true
    private var session: CLServiceSession?
    private var monitoring: Task<CLMonitor, Never>?
    private var listening: Task<Void, Never>?
    /// The places that plans need, as `watch` heard last.
    private var needed: Set<String> = []
    /// One change of what iOS watches after the other.
    private var changing: Task<Void, Never>?

    private static let timeToAnswer = Duration.seconds(30)

    init(places: Places) { self.places = places }

    var waiting: [Arrival] {
        read()
        return Arrival.waiting(kept.waiting, adding: nil, at: .now)
    }

    /// Call whenever the app is started, also by iOS for a crossing: iOS tells of it only to whoever listens again.
    func start() {
        read()
        guard !kept.spots.isEmpty, manager.authorizationStatus == .authorizedAlways else { return }
        _ = monitorTask()
    }

    /// The names of the places that are kept. Nil: they cannot be read now.
    var known: Set<String>? {
        read()
        return isUnread ? nil : Set(kept.spots.keys)
    }

    /// Whoever keeps the plans has it now.
    func told(_ arrival: Arrival) {
        read()
        kept.waiting.removeAll { $0 == arrival }
        keep()
    }

    /// "burası evim": where he stands now is this place from now on.
    func remember(_ name: String) async throws -> String {
        read()
        guard !isUnread, UIApplication.shared.isProtectedDataAvailable else { throw Refusal(description: said("Telefon kilitliyken yer kaydedemiyorum.", "I can't save a place while the phone is locked.")) }
        // behind other apps iOS shows no question, and nobody would ever answer it
        if UIApplication.shared.applicationState == .active { await places.ask() }
        let location = try await places.exactLocation()
        kept.spots[name] = Spot(location)
        kept.sides[name] = Side(isInside: true, since: .distantPast)
        keep()
        let previous = changing
        changing = Task {
            await previous?.value
            // a plan may have waited for this place since it was forgotten
            guard manager.authorizationStatus == .authorizedAlways, monitoring != nil || needed.contains(name) else { return }
            let monitor = await monitorTask().value
            let isWatched = await monitor.identifiers.contains(name)
            guard isWatched || needed.contains(name) else { return }
            await monitor.remove(name)
            await add(name, to: monitor)
            if session == nil { session = CLServiceSession(authorization: .always) }
        }
        await changing?.value
        return said("Burayı \(Self.called(name)) olarak kaydettim. Konum telefonda kalır.", "I saved this place as \(Self.called(name)). Where it is stays on your phone.")
    }

    /// "ev konumumu unut": asks once, and then forgets where this place is.
    func forgetAsked(_ name: String) async throws -> String {
        read()
        let called = Self.called(name)
        guard !isUnread else { throw Refusal(description: said("Yerlerini şu an okuyamıyorum.", "I can't read your places right now.")) }
        guard kept.spots[name] != nil else { return said("\(called.capitalizedFirst) neresi zaten kayıtlı değil.", "I haven't saved where \(called) is.") }
        let inquiry = Inquiry(
            question: said("\(called.capitalizedFirst) konumunu unutayım mı?", "Shall I forget where \(called) is?"), place: "Freefall",
            content: Self.consequence(plans: plansNeeding(name)), yes: said("Unut", "Forget it"), no: Inquiry.goBack
        )
        guard await ask(inquiry, .now + Self.timeToAnswer) == true else { return said("Tamam, unutmadım.", "Okay, I kept it.") }
        try forget([name])
        return said("\(called.capitalizedFirst) konumunu unuttum.", "I forgot where \(called) is.")
    }

    /// What he is told before a place is deleted.
    static func consequence(plans: Int) -> String {
        guard plans > 0 else { return said("Nerede olduğu bu telefondan silinir.", "Where it is gets deleted from this phone.") }
        return said(
            "\(plans) plan bu yeri bekliyor. Listede kalır, yer yeniden kaydedilene kadar yapılmaz.",
            plans == 1
                ? "1 plan waits for this place. It stays in the list and doesn't happen until the place is saved again."
                : "\(plans) plans wait for this place. They stay in the list and don't happen until the place is saved again."
        )
    }

    /// Gone from the disk first, then out of what iOS watches.
    func forget(_ names: Set<String>) throws {
        read()
        guard !isUnread else { throw Refusal(description: said("Yerlerini şu an okuyamıyorum.", "I can't read your places right now.")) }
        var left = kept
        for name in names { left.forget(name) }
        try file.put(left)
        kept = left
        let previous = changing
        changing = Task {
            await previous?.value
            // iOS keeps what was watched before, also if the app has not listened since it started
            let monitor = await opened().value
            let monitored = await monitor.identifiers
            for name in kept.unwanted(monitored, needed: Set(monitored)) { await monitor.remove(name) }
            if await monitor.identifiers.isEmpty { endSession() }
        }
    }

    /// A plan of this place is about to be made. Asks for all that is needed to watch it, and throws what he has to hear if that is not there.
    func prepare(_ name: String) async throws {
        read()
        guard !isUnread else { throw Refusal(description: said("Yerlerini şu an okuyamıyorum, o yüzden planlamadım.", "I can't read your places right now, so I didn't plan it.")) }
        try await allow()
        let here = try? await places.exactLocation()
        if let spot = kept.spots[name] {
            // whoever stands there while he plans it has not just arrived
            kept.sides[name] = here.map { Side(isInside: spot.holds($0), since: .distantPast) }
        } else {
            guard let here else { throw Refusal(description: said("Nerede olduğunu bulamadım, o yüzden planlamadım.", "I couldn't find where you are, so I didn't plan it.")) }
            let called = Self.called(name)
            let inquiry = Inquiry(
                question: said("Şu an \(called) olarak kaydedeyim mi?", "Is this \(called)? Shall I save it?"), place: "Freefall",
                content: said("Konum yalnızca telefonda kalır.", "Where it is stays on your phone."), yes: said("Evet, burası", "Yes, it's here"), no: Inquiry.goBack
            )
            guard await ask(inquiry, .now + Self.timeToAnswer) == true else {
                throw Refusal(description: said("\(called.capitalizedFirst) neresi bilmiyorum, o yüzden planlamadım. Oradayken “burası \(called)” de, sonra yeniden söyle.", "I don't know where \(called) is, so I didn't plan it. When you're there, say “this is \(called)”, then ask again."))
            }
            kept.spots[name] = Spot(here)
            kept.sides[name] = Side(isInside: true, since: .distantPast)
        }
        keep()
    }

    /// Watches just the places that these plans need.
    func watch(_ watched: [Watched]) {
        read()
        let names = Watched.places(watched)
        needed = names
        guard !isUnread else { return }
        // nothing was ever watched, and nothing is asked for before that
        guard monitoring != nil || !names.isDisjoint(with: kept.spots.keys) else { return }
        guard manager.authorizationStatus == .authorizedAlways else { return }
        let previous = changing
        changing = Task {
            await previous?.value
            let monitor = await monitorTask().value
            let monitored = await monitor.identifiers
            for name in kept.unwanted(monitored, needed: names) { await monitor.remove(name) }
            let there = await monitor.identifiers
            for name in names where !there.contains(name) { await add(name, to: monitor) }
            if names.isEmpty {
                endSession()
            } else if session == nil {
                session = CLServiceSession(authorization: .always)
            }
        }
    }

    private func endSession() {
        session?.invalidate()
        session = nil
    }

    /// Only one monitor of a name may be open. iOS keeps what it watches, also while the app is not running.
    private func opened() -> Task<CLMonitor, Never> {
        if let monitoring { return monitoring }
        let made = Task { await CLMonitor("freefall") }
        monitoring = made
        return made
    }

    /// The monitor, with somebody who hears what it tells.
    private func monitorTask() -> Task<CLMonitor, Never> {
        let made = opened()
        guard listening == nil else { return made }
        // without it iOS does not wake the app for what was watched before
        if session == nil { session = CLServiceSession(authorization: .always) }
        listening = Task {
            let monitor = await made.value
            do {
                for try await event in await monitor.events {
                    switch event.state {
                    case .satisfied: happened(event.identifier, isInside: true, at: event.date)
                    case .unsatisfied: happened(event.identifier, isInside: false, at: event.date)
                    default: break
                    }
                }
            } catch { onNote("the places are not watched any more: \(error)") }
        }
        return made
    }

    private func add(_ name: String, to monitor: CLMonitor) async {
        guard let spot = kept.spots[name] else { return }
        let circle = CLMonitor.CircularGeographicCondition(center: spot.center, radius: Spot.radius)
        if let side = kept.sides[name] {
            await monitor.add(circle, identifier: name, assuming: side.isInside ? .satisfied : .unsatisfied)
        } else {
            await monitor.add(circle, identifier: name)
        }
    }

    private func happened(_ name: String, isInside: Bool, at date: Date) {
        read()
        guard !isUnread else { return onNote("a place was crossed, and the places cannot be read") }
        let edge = kept.crossed(name, isInside: isInside, at: date, now: .now)
        keep()
        if edge != nil { onArrival() }
    }

    /// iOS asks him, the first time, and only while the app is in front. After that only its settings help.
    private func allow() async throws {
        let refusal = Refusal(description: said("Bunun için konumuna “Her Zaman” izin vermen ve tam konumun açık olması gerekiyor. Ayarlar'da Freefall'ın konum izninden aç, sonra yeniden söyle.", "For this I need your location set to “Always”, with precise location on. Turn that on for Freefall in Settings, then ask again."))
        if manager.authorizationStatus != .authorizedAlways {
            guard UIApplication.shared.applicationState != .background else {
                throw Refusal(description: said("Bunun için bir kere izin vermen gerekiyor. Freefall'ı açıp yeniden söyle.", "For this you have to allow something once. Open Freefall and ask again."))
            }
            await places.ask()
            if manager.authorizationStatus == .authorizedWhenInUse { await askAlways() }
        }
        guard manager.authorizationStatus == .authorizedAlways, manager.accuracyAuthorization == .fullAccuracy else { throw refusal }
    }

    /// Nothing says when he has answered, or that iOS did not ask: the app is not active while its question is on the screen.
    private func askAlways() async {
        // the question before this one may still be going away
        for _ in 0..<20 where UIApplication.shared.applicationState != .active { try? await Task.sleep(for: .milliseconds(100)) }
        manager.requestAlwaysAuthorization()
        let start = ContinuousClock.now
        var wasAsked = false
        while ContinuousClock.now - start < Self.timeToAnswer, manager.authorizationStatus != .authorizedAlways {
            let isActive = UIApplication.shared.applicationState == .active
            if wasAsked && isActive { return }
            if !wasAsked && !isActive { wasAsked = true }
            if !wasAsked && ContinuousClock.now - start > .seconds(2) { return }
            try? await Task.sleep(for: .milliseconds(100))
        }
    }

    /// "ev" for "home", in his language.
    static func called(_ name: String) -> String {
        switch name {
        case "home": said("ev", "home")
        case "work": said("iş", "work")
        default: name
        }
    }

    private func read() {
        guard isUnread else { return }
        switch file.read() {
        case let .content(content): kept = content
        case .nothing: break
        case .notNow: return
        }
        isUnread = false
    }

    private func keep() {
        guard !isUnread else { return }
        do { try file.put(kept) } catch { onNote("the places were not written down: \(error)") }
    }
}
