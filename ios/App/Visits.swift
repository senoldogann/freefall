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

    private let people = People()
    private var later: Later?
    /// Whoever comes later than this wants something else by now.
    private static let patience = Duration.seconds(90)

    /// Returns what to tell the owner, nothing if the other app is open.
    func go(to links: [String], in app: String) async throws -> String {
        var places: [URL] = []
        for link in links { places.append(try await people.link(link)) }
        guard UIApplication.shared.applicationState == .active else {
            later = Later(links: places)
            return "Freefall'a dokun, \(app) açılsın."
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
struct People: Sendable {
    enum Failure: Error { case notAllowed, unknown, several, noNumber, noCountry }

    /// The link with a number in the place of every name in braces.
    func link(_ text: String) async throws -> URL {
        var text = text
        while let start = text.firstIndex(of: "{"), let end = text[start...].firstIndex(of: "}") {
            let name = String(text[text.index(after: start)..<end])
            let number = try await number(of: name.removingPercentEncoding ?? name)
            // only this app wants to know the country as well
            text.replaceSubrange(start...end, with: text.hasPrefix("whatsapp") ? try Self.international(number) : Dial.digits(number.stringValue))
        }
        guard let link = URL(string: Dial.escaped(text), encodingInvalidCharacters: false) else { throw Visits.Failure.unreadable }
        return link
    }

    private func number(of name: String) async throws -> CNPhoneNumber {
        let store = CNContactStore()
        // asked only once somebody is to be called or written to
        guard (try? await store.requestAccess(for: .contacts)) == true else { throw Failure.notAllowed }
        let keys = [CNContactFormatter.descriptorForRequiredKeys(for: .fullName), CNContactNicknameKey as any CNKeyDescriptor, CNContactPhoneNumbersKey as any CNKeyDescriptor]
        // "Annem" may stand there as "Anne", and "Eşim" as "Eş"
        let spellings = [name] + ["ım", "im", "um", "üm", "m"].filter { name.count > 3 && Self.plain(name).hasSuffix($0) }.prefix(1).map { String(name.dropLast($0.count)) }
        let names = { (one: CNContact) in [CNContactFormatter.string(from: one, style: .fullName) ?? "", one.nickname, one.givenName] }
        // iOS finds Aliye for "Ali", too. Nobody else is taken for him, and of several he is the one who is called just that
        let meant = try spellings.lazy.map { spelling in
            let found = try store.unifiedContacts(matching: CNContact.predicateForContacts(matchingName: spelling), keysToFetch: keys).filter { Dial.isCalled(spelling, names($0)) }
            let wanted = Self.plain(spelling)
            return [found.filter { Self.plain(names($0)[0]) == wanted }, found.filter { names($0).map(Self.plain).contains(wanted) }, found].first { !$0.isEmpty } ?? []
        }.first { !$0.isEmpty }
        guard let meant else { throw Failure.unknown }
        guard meant.count == 1, let person = meant.first else { throw Failure.several }
        let mobile = person.phoneNumbers.first { [CNLabelPhoneNumberMobile, CNLabelPhoneNumberiPhone].contains($0.label) }
        guard let number = (mobile ?? person.phoneNumbers.first)?.value else { throw Failure.noNumber }
        return number
    }

    private static func plain(_ name: String) -> String { name.trimmingCharacters(in: .whitespaces).lowercased(with: Locale(identifier: "tr_TR")) }

    private static func international(_ number: CNPhoneNumber) throws -> String {
        let digits = Dial.digits(number.stringValue)
        if digits.hasPrefix("+") { return String(digits.dropFirst()) }
        if digits.hasPrefix("00") { return String(digits.dropFirst(2)) }
        // iOS remembers in which country a number was saved, but has no official way to ask
        let full = NSSelectorFromString("fullyQualifiedDigits")
        guard number.responds(to: full), let known = number.perform(full)?.takeUnretainedValue() as? String, known.hasPrefix("+") else { throw Failure.noCountry }
        return String(Dial.digits(known).dropFirst())
    }
}
