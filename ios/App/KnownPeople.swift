import Contacts
import Looks
import Reflex

/// What the recognizer took his requests for. Several may be under way, and a name belongs to the one in which he said it.
struct Heard {
    struct Said: Equatable {
        /// Another one for each, so that an answer that comes late is not taken for the next one.
        fileprivate(set) var number = 0
        /// The likeliest first.
        fileprivate(set) var readings: [String] = []
        /// The number under which an agent is at it, if one is.
        fileprivate(set) var request: String?
    }

    private var count = 0
    /// What he has just said.
    private var last = Said()
    private var underWay: [String: Said] = [:]

    private mutating func counted(_ readings: [String]) -> Said {
        count += 1
        return Said(number: count, readings: readings)
    }

    mutating func hear(_ readings: [String]) { last = counted(readings) }

    mutating func goesOn(as request: String, after words: String?, isWanted: (String) -> Bool) {
        underWay = underWay.filter { isWanted($0.key) }
        var said = words.map { counted([$0]) } ?? last
        said.request = request
        underWay[request] = said
    }

    /// Nil, and one of which nobody here has heard: what he has just said.
    func said(for request: String?) -> Said { request.flatMap { underWay[$0] } ?? last }

    /// Whether he has neither stopped it nor, where no agent is at it, said something else since.
    func isStill(_ said: Said, isWanted: (String) -> Bool) -> Bool { said.request.map(isWanted) ?? (said.number == last.number) }
}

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

    private var heard = Heard()
    /// For which request something is done right now. Nil: for what he has just said, or for something planned.
    var request: () -> String? = { nil }
    /// Whether it is still to be done.
    var isWanted: (String) -> Bool = { _ in true }
    /// Whether the owner waits for what is being done, and can be asked.
    var isOwnerThere = true
    /// Asks the owner something, until then. Nil: he did not answer.
    var ask: (Inquiry, ContinuousClock.Instant) async -> Bool? = { _, _ in nil }
    /// What may stand in the log: never a name.
    var onNote: (String) -> Void = { _ in }

    /// For all questions about one name together. The Mac waits a little longer (`WHO_PATIENCE` in `mac/src/agent/errand.rs`).
    private static let timeToAnswer = Duration.seconds(40)
    /// Who was taken from memory last. If he says the same again right away, it was the wrong one.
    private var taken: (key: String?, said: Int, at: ContinuousClock.Instant)?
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
    func hear(_ readings: [String]) { heard.hear(readings) }

    /// An agent is at it from now on, under this number, whatever he says next. Without `words` it is what he has just said, and with them one that has waited.
    func goesOn(as request: String, after words: String? = nil) { heard.goesOn(as: request, after: words, isWanted: isWanted) }

    func meet(_ name: String) async throws -> Person {
        let asked = heard.said(for: request()), until = ContinuousClock.now + Self.timeToAnswer
        let person = try await find(name, for: asked, until: until)
        // iOS may have asked for the contacts meanwhile, for as long as he liked
        try isStillAsked(asked, until: until)
        return person
    }

    /// He may have stopped the request while he was asked, or taken too long.
    private func isStillAsked(_ asked: Heard.Said, until: ContinuousClock.Instant) throws {
        guard heard.isStill(asked, isWanted: isWanted), .now < until else { throw Failure.unanswered }
    }

    /// Asked only where nobody can be taken for certain.
    private func find(_ name: String, for asked: Heard.Said, until: ContinuousClock.Instant) async throws -> Person {
        let (isOwnerThere, readings) = (isOwnerThere, asked.readings)
        guard (try? await CNContactStore().requestAccess(for: .contacts)) == true else { throw Failure.notAllowed }
        // where iOS shows a part of the contacts only, somebody else of that name may be missing
        let isWhole = CNContactStore.authorizationStatus(for: .contacts) == .authorized
        let key = PersonFinder.key(name, in: readings)
        // the next part of the same job asks for him again, and that is not the owner's word
        let isSaidAgain = taken.map { $0.key == key && $0.said != asked.number && .now - $0.at < Self.rightAway } ?? false
        taken = nil
        let everybody = try await Self.everybody()
        onNote("looks for a name among \(everybody.count) contacts, all of them: \(isWhole)")
        let (likely, areMore): ([Person], Bool)
        switch PersonFinder(people: everybody, known: isSaidAgain ? [:] : load() ?? [:]).find(name, in: readings) {
        case let .one(person) where isWhole: return person
        case let .remembered(person):
            taken = (key, asked.number, .now)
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
            taken = nil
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
            taken = nil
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
