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
        /// So many are called like that that he has to say more of the name.
        case tooMany
        /// Only he could say, and he did not, or nobody is there.
        case unanswered
        case noNumber, noCountry
    }

    /// What the recognizer took the last request for, the likeliest first.
    private var readings: [String] = []
    /// Counts the requests, so that an answer that comes late is not taken for the next one.
    private var request = 0
    /// Whether the owner waits for what is being done, and can be asked.
    var isOwnerThere = true
    /// Asks the owner something, until then. Nil: he did not answer.
    var ask: (Inquiry, ContinuousClock.Instant) async -> Bool? = { _, _ in nil }
    /// What may stand in the log: never a name.
    var onNote: (String) -> Void = { _ in }

    /// For all questions about one name together. The Mac waits a little longer (`WHO_PATIENCE` in `mac/src/agent/errand.rs`).
    private static let timeToAnswer = Duration.seconds(40)
    /// Who was taken from memory last. If he says the same again right away, it was the wrong one.
    private var last: (key: String?, request: Int, at: ContinuousClock.Instant)?
    private static let rightAway = Duration.seconds(60)

    /// Whom he meant by what was heard, once he has said yes.
    private let file = KeptFile<[String: String]>("people.json")
    /// Nil as long as the file cannot be read. Nothing is written over it then; forgetting takes it whole.
    private var known: [String: String]?

    private func load() -> [String: String]? {
        if let known { return known }
        switch file.read() {
        case let .content(kept): known = kept
        case .nothing: known = [:]
        case .notNow: break
        }
        return known
    }

    nonisolated static var isAllowed: Bool { [.authorized, .limited].contains(CNContactStore.authorizationStatus(for: .contacts)) }

    /// Call with every new request, and with nothing when the owner has stopped it.
    func hear(_ readings: [String]) {
        self.readings = readings
        request += 1
    }

    func meet(_ name: String) async throws -> Person {
        let (request, until) = (request, ContinuousClock.now + Self.timeToAnswer)
        let person = try await find(name, for: request, until: until)
        // iOS may have asked for the contacts meanwhile, for as long as he liked
        try isStillAsked(request, until: until)
        return person
    }

    /// He may have stopped the request while he was asked, or taken too long.
    private func isStillAsked(_ request: Int, until: ContinuousClock.Instant) throws {
        guard request == self.request, .now < until else { throw Failure.unanswered }
    }

    /// Asked only where nobody can be taken for certain.
    private func find(_ name: String, for asked: Int, until: ContinuousClock.Instant) async throws -> Person {
        let (isOwnerThere, readings) = (isOwnerThere, readings)
        guard (try? await CNContactStore().requestAccess(for: .contacts)) == true else { throw Failure.notAllowed }
        // where iOS shows a part of the contacts only, somebody else of that name may be missing
        let isWhole = CNContactStore.authorizationStatus(for: .contacts) == .authorized
        let key = PersonFinder.key(name, in: readings)
        // the next part of the same job asks for him again, and that is not the owner's word
        let isSaidAgain = last.map { $0.key == key && $0.request != request && .now - $0.at < Self.rightAway } ?? false
        last = nil
        let everybody = try await Self.everybody()
        onNote("looks for a name among \(everybody.count) contacts, all of them: \(isWhole)")
        let (likely, areMore): ([Person], Bool)
        switch PersonFinder(people: everybody, known: isSaidAgain ? [:] : load() ?? [:]).find(name, in: readings) {
        case let .one(person) where isWhole: return person
        case let .remembered(person):
            last = (key, request, .now)
            return person
        case let .one(person): (likely, areMore) = ([person], false)
        case let .ask(people, more): (likely, areMore) = (people, more)
        case .nobody: throw Failure.unknown
        }
        guard isOwnerThere else { throw Failure.unanswered }
        for person in likely {
            switch await ask(Inquiry(question: localized("Onu mu dedin?"), place: localized("Duyduğum: \(name)"), content: person.title, yes: localized("Evet"), no: localized("Hayır")), until) {
            case true?:
                try isStillAsked(asked, until: until)
                remember(person, as: key)
                return person
            case false?: continue
            case nil: throw Failure.unanswered
            }
        }
        throw areMore ? Failure.tooMany : Failure.nobodyOfThem
    }

    /// The next time nobody asks. Written here and now, as forgetting is, so that the one cannot undo the other.
    private func remember(_ person: Person, as key: String?) {
        guard let key, var known = load() else { return }
        known[key] = person.id
        self.known = known
        do { try file.put(known) } catch { self.known = nil; onNote("a name was not kept: \(error)") }
    }

    /// What the Mac has forgotten is not kept here either, and gone from the disk. What cannot be read now goes
    /// whole: to be asked once more is the whole cost, and a name left behind cannot be taken back.
    func forget(_ forgotten: Forgotten) {
        let left = load().map(forgotten.leaving)
        if left == nil || left != known || left?.isEmpty == true {
            known = left ?? [:]
            last = nil
            write()
        }
        // Whom a misheard name meant is looked up in the contacts, without holding anything up. Only the
        // entries that were there are judged, so what is remembered meanwhile is neither lost nor brought back.
        guard let left, !left.isEmpty else { return }
        Task { [weak self] in
            let names = (try? await Self.everybody()).map { Dictionary($0.map { ($0.id, $0.title) }, uniquingKeysWith: { first, _ in first }) }
            guard let self, let known = load() else { return }
            let judged = known.filter { left[$0.key] == $0.value }
            let kept = known.filter { left[$0.key] != $0.value }.merging(forgotten.leaving(judged, called: names)) { _, new in new }
            guard kept != known else { return }
            self.known = kept
            last = nil
            write()
        }
    }

    private func write() {
        do {
            if known?.isEmpty == true { try file.erase() } else if let known { try file.put(known) }
        } catch { known = nil; onNote("a name was not forgotten: \(error)") }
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
