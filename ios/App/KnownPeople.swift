import Contacts
import Reflex

/// The names in the owner's contacts, to understand whom he means. They stay on this phone.
enum KnownPeople {
    /// Nobody, as long as he has not allowed it.
    @concurrent static func spelling() async -> Spelling {
        guard isAllowed else { return Spelling(names: []) }
        let keys = [CNContactGivenNameKey, CNContactFamilyNameKey, CNContactNicknameKey] as [any CNKeyDescriptor]
        var names: [String] = []
        try? CNContactStore().enumerateContacts(with: CNContactFetchRequest(keysToFetch: keys)) { one, _ in names += [one.givenName, one.familyName, one.nickname] }
        return Spelling(names: names)
    }

    static var isAllowed: Bool { [.authorized, .limited].contains(CNContactStore.authorizationStatus(for: .contacts)) }
}
