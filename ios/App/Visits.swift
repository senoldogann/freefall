import Contacts
import Reflex
import UIKit

/// Opens other apps for the owner. iOS lets only the app in front do that, so if this one is not, it waits for his finger.
@MainActor
final class Visits {
    enum Failure: Error { case unreadable, noSuchApp }

    private struct Later {
        let links: [URL]
        let since = ContinuousClock.now
    }

    private let dialer: Dialer
    private var later: Later?
    /// Whoever comes later than this wants something else by now.
    private static let patience = Duration.seconds(90)

    init(people: KnownPeople) { dialer = Dialer(people: people) }

    /// Returns what to tell the owner, nothing if the other app is open.
    func go(to links: [String], in app: String) async throws -> String {
        var places: [URL] = []
        for link in links { places.append(try await dialer.link(link)) }
        guard UIApplication.shared.applicationState == .active else {
            later = Later(links: places)
            return localized("Freefall'a dokun, \(app) açılsın.")
        }
        try await open(places)
        return ""
    }

    /// Call whenever the app has come to the front.
    func goOn() {
        guard let waiting = later else { return }
        later = nil
        guard ContinuousClock.now - waiting.since < Self.patience else { return }
        Task { try? await open(waiting.links) }
    }

    private func open(_ links: [URL]) async throws {
        for link in links where await UIApplication.shared.open(link) { return }
        throw Failure.noSuchApp
    }
}

/// The numbers of the people the owner names. They go into a link on this phone and nowhere else, not even to his Mac.
@MainActor
struct Dialer {
    let people: KnownPeople

    /// The link with a number in the place of every name in braces.
    func link(_ text: String) async throws -> URL {
        var text = text
        while let start = text.firstIndex(of: "{"), let end = text[start...].firstIndex(of: "}") {
            let name = String(text[text.index(after: start)..<end])
            let number = try people.number(of: await people.meet(name.removingPercentEncoding ?? name))
            // only this app wants to know the country as well
            text.replaceSubrange(start...end, with: text.hasPrefix("whatsapp") ? try Self.international(number) : Dial.digits(number.stringValue))
        }
        guard let link = URL(string: Dial.escaped(text), encodingInvalidCharacters: false) else { throw Visits.Failure.unreadable }
        return link
    }

    private static func international(_ number: CNPhoneNumber) throws -> String {
        let digits = Dial.digits(number.stringValue)
        if digits.hasPrefix("+") { return String(digits.dropFirst()) }
        if digits.hasPrefix("00") { return String(digits.dropFirst(2)) }
        // iOS remembers in which country a number was saved, but has no official way to ask
        let full = NSSelectorFromString("fullyQualifiedDigits")
        guard number.responds(to: full), let known = number.perform(full)?.takeUnretainedValue() as? String, known.hasPrefix("+") else { throw KnownPeople.Failure.noCountry }
        return String(Dial.digits(known).dropFirst())
    }
}
