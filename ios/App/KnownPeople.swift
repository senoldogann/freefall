import Contacts
import Looks
import Reflex

/// Finds out whom the owner means by a name. The list of his contacts stays on this phone; the Mac hears the one name he means.
@MainActor
final class KnownPeople {
    enum Failure: Error {
        case notAllowed, unknown
        /// He said that it is none of them.
        case nobodyOfThem
        /// Only he could say, and he did not, or nobody is there.
        case unanswered
        case noNumber, noCountry
    }

    /// What the recognizer took the last request for, the likeliest first.
    var readings: [String] = []
    /// Asks the owner something. Nil: he did not answer.
    var ask: (Inquiry) async -> Bool? = { _ in nil }
    var onProblem: (String) -> Void = { _ in }

    /// Whom he meant by what was heard, once he has said yes.
    private let file = KeptFile<[String: String]>("people.json")
    private lazy var known: [String: String] = if case let .content(known) = file.read() { known } else { [:] }

    nonisolated static var isAllowed: Bool { [.authorized, .limited].contains(CNContactStore.authorizationStatus(for: .contacts)) }

    /// Asked only where nobody can be taken for certain.
    func meet(_ name: String) async throws -> Person {
        guard (try? await CNContactStore().requestAccess(for: .contacts)) == true else { throw Failure.notAllowed }
        // where iOS shows a part of the contacts only, somebody else of that name may be missing
        let isWhole = CNContactStore.authorizationStatus(for: .contacts) == .authorized
        let likely: [Person]
        switch PersonFinder(people: try await Self.everybody(), known: known).find(name, in: readings) {
        case let .one(person) where isWhole: return person
        case let .one(person): likely = [person]
        case let .ask(people): likely = people
        case .nobody: throw Failure.unknown
        }
        for person in likely {
            switch await ask(Inquiry(question: "Onu mu dedin?", place: "Rehberinden", content: person.title, yes: "Evet")) {
            case true?:
                await remember(person, as: name)
                return person
            case false?: continue
            case nil: throw Failure.unanswered
            }
        }
        throw Failure.nobodyOfThem
    }

    /// The next time nobody asks.
    private func remember(_ person: Person, as name: String) async {
        guard let key = PersonFinder.key(name, in: readings) else { return }
        known[key] = person.id
        do { try await file.write(known) } catch { onProblem("a name was not kept: \(error)") }
    }

    /// The number of somebody, his mobile one if he has any.
    func number(of person: Person) throws -> CNPhoneNumber {
        let found = try CNContactStore().unifiedContact(withIdentifier: person.id, keysToFetch: [CNContactPhoneNumbersKey as any CNKeyDescriptor]).phoneNumbers
        let mobile = found.first { [CNLabelPhoneNumberMobile, CNLabelPhoneNumberiPhone].contains($0.label) }
        guard let number = (mobile ?? found.first)?.value else { throw Failure.noNumber }
        return number
    }

    @concurrent private static func everybody() async throws -> [Person] {
        let spoken = [CNContactPhoneticGivenNameKey, CNContactPhoneticFamilyNameKey]
        let keys = ([CNContactGivenNameKey, CNContactFamilyNameKey, CNContactNicknameKey, CNContactOrganizationNameKey] + spoken) as [any CNKeyDescriptor]
        let request = CNContactFetchRequest(keysToFetch: keys + [CNContactFormatter.descriptorForRequiredKeys(for: .fullName)])
        var people: [Person] = []
        try CNContactStore().enumerateContacts(with: request) { one, _ in
            let title = CNContactFormatter.string(from: one, style: .fullName) ?? one.organizationName
            guard !title.isEmpty else { return }
            people.append(Person(id: one.identifier, title: title, names: [one.givenName, one.familyName, one.nickname, one.organizationName, one.phoneticGivenName, one.phoneticFamilyName]))
        }
        return people
    }
}
