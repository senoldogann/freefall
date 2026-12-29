import Foundation
import LocalAuthentication
import Looks
import Observation

/// What the owner keeps for forms and pages to sign in. Nobody but this app has it: the engine is told names, parts and places, and what is in a part leaves here
/// once, for one field, after he has agreed with his face (`Here`).
@MainActor
@Observable
final class Vault {
    /// Everything about an entry but what is in it.
    struct Entry: Codable, Equatable, Identifiable {
        struct Part: Codable, Equatable {
            let name: String
            /// Where its value lies. A new value lies in a new place, so that whatever goes wrong the old one is still whole.
            let id: UUID
        }

        let id: UUID
        let kind: VaultKind
        let name: String
        let place: Place?
        let parts: [Part]
    }

    /// Where alone a login goes.
    enum Place: Codable, Equatable {
        case host(String)
        case app(id: String, name: String)

        var name: String {
            switch self {
            case let .host(host): host
            case let .app(_, name): name
            }
        }
    }

    enum Trouble: LocalizedError, Equatable {
        case noName, nameTaken, noPlace, noSuchApp(String), empty, notKept, gone, noFace

        var errorDescription: String? {
            switch self {
            case .noName: localized("Kayda bir ad ver.")
            case .nameTaken: localized("Bu adda bir kayıt var. Başka bir ad ver.")
            case .noPlace: localized("Hangi siteye ya da uygulamaya ait olduğunu yaz.")
            case let .noSuchApp(name): localized("“\(name)” adında bir uygulama bulamadım. Site ise adresini tam yaz.")
            case .empty: localized("Saklanacak bir şey yaz.")
            case .notKept: localized("Kasaya ulaşamadım, hiçbir şey değişmedi. Telefonunun bir parolası olduğundan emin ol.")
            case .gone: localized("Buradaki parola artık okunamıyor. Face ID yeniden kurulduysa silinmiştir, yeniden yaz.")
            case .noFace: localized("Face ID kullanılamadı. iOS Ayarlar'da Face ID'ye ve Freefall'un iznine bak.")
            }
        }
    }

    /// For the engine (`core::vault::Entry`).
    struct Wire: Encodable, Equatable {
        struct Part: Encodable, Equatable {
            let name: String
            let is_secret: Bool
        }

        enum Place: Encodable, Equatable {
            case host(String), app(String)

            private enum Key: CodingKey { case host, app }

            func encode(to encoder: any Encoder) throws {
                var fields = encoder.container(keyedBy: Key.self)
                switch self {
                case let .host(host): try fields.encode(host, forKey: .host)
                case let .app(id): try fields.encode(id, forKey: .app)
                }
            }
        }

        let name: String
        let place: Place?
        let parts: [Part]
    }

    /// What he has agreed to in this request, by the names of entries and parts. What was taken is not here any more.
    private struct Opened {
        let request: String
        var values: [String: [String: String]]
    }

    private(set) var entries: [Entry] = []
    /// Whether he has shown his face for the pages.
    private(set) var isOpen = false
    /// For the log. No name of an entry is in it.
    @ObservationIgnored var onNote: (String) -> Void = { _ in }
    @ObservationIgnored private var opened: Opened?
    @ObservationIgnored private var leftAt: ContinuousClock.Instant?
    @ObservationIgnored private let shelf: VaultShelf

    init(shelf: VaultShelf) { self.shelf = shelf }

    /// Reads what there is. Where the Keychain does not say, as on a locked phone, there is nothing for now.
    func look() {
        do { entries = try shelf.entries() } catch {
            entries = []
            onNote("the vault cannot be read: \(error)")
        }
    }

    /// For the engine, without a value.
    var wire: [Wire] {
        entries.map { entry in
            let place: Wire.Place? = switch entry.place {
            case let .host(host): .host(host)
            case let .app(id, _): .app(id)
            case nil: nil
            }
            let secrets = Set(entry.kind.parts(like: entry.parts.map(\.name)).filter(\.isSecret).map(\.name))
            return Wire(name: entry.name, place: place, parts: entry.parts.map { .init(name: $0.name, is_secret: secrets.contains($0.name)) })
        }
    }

    // MARK: for one request

    /// Opens an entry for this request once he has shown his face. False: he changed his mind.
    func open(_ name: String, for request: String) async throws -> Bool {
        if opened?.request != request { close() }
        guard let entry = entries.first(where: { $0.name == name }), let values = try await values(of: entry, why: localized("\(name) kaydını bu istekte kullanmak için")) else { return false }
        opened = Opened(request: request, values: (opened?.values ?? [:]).merging([name: values]) { $1 })
        return true
    }

    /// What is in this part, once. Nil: he has not agreed to it for this request, or it was taken already.
    func take(_ part: String, of entry: String, for request: String) -> String? {
        opened?.request == request ? opened?.values[entry]?.removeValue(forKey: part) : nil
    }

    /// The request is over, or the phone was locked.
    func close() { opened = nil }

    // MARK: for the pages

    /// False: he changed his mind.
    func unlock() async throws -> Bool {
        guard try await shelf.face(localized("Kasanı açmak için")) != nil else { return false }
        entries = try shelf.entries()
        isOpen = true
        return true
    }

    func shut() { (isOpen, leftAt) = (false, nil) }

    /// He may only be fetching a password from another app, so what he has written waits for him a while.
    func appLeft() { leftAt = .now }

    func appCame() {
        if let leftAt, ContinuousClock.now - leftAt > Self.patience { shut() }
        leftAt = nil
    }

    private static let patience = Duration.seconds(60)

    /// What is in an entry, by the names of its parts, after he has shown his face. Nil: he changed his mind.
    func values(of entry: Entry, why: String) async throws -> [String: String]? {
        guard let face = try await shelf.face(why) else { return nil }
        return try Dictionary(uniqueKeysWithValues: entry.parts.map { ($0.name, try shelf.value($0.id, face)) })
    }

    /// Keeps a new entry, or `old` as he has changed it. What he left empty stays as it was.
    func save(_ draft: VaultDraft, kind: VaultKind, in old: Entry?, apps: [(id: String, name: String)]) throws {
        // what could not be read must not be written over
        entries = try shelf.entries()
        // the engine and whoever thinks know an entry by its name, which stands in quotes there
        let name = draft.name.filter { !"\"\\<>{}".contains($0) && !$0.isNewline }.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else { throw Trouble.noName }
        guard !entries.contains(where: { $0.id != old?.id && $0.name.lowercased(with: Self.turkish) == name.lowercased(with: Self.turkish) }) else { throw Trouble.nameTaken }
        let place = kind == .login ? try Self.place(draft.place, among: apps) : nil
        var written: [UUID] = []
        do {
            let parts: [Entry.Part] = try kind.parts(like: old?.parts.map(\.name) ?? []).compactMap { part in
                let value = draft.values[part.name] ?? ""
                // a space at the end of a password may belong to it
                let isEmpty = value.trimmingCharacters(in: .whitespaces).isEmpty
                guard !isEmpty else { return old?.parts.first { $0.name == part.name } }
                let new = Entry.Part(name: part.name, id: UUID())
                try shelf.keep(part.isSecret ? value : value.trimmingCharacters(in: .whitespaces), new.id, part.isSecret)
                written.append(new.id)
                return new
            }
            guard !parts.isEmpty else { throw Trouble.empty }
            let entry = Entry(id: old?.id ?? UUID(), kind: kind, name: name, place: place, parts: parts)
            let index = entries.firstIndex { $0.id == entry.id }
            let all = index.map { entries[..<$0] + [entry] + entries[($0 + 1)...] } ?? entries + [entry]
            try shelf.list(Array(all))
            entries = Array(all)
            // nothing leads to these any more
            drop(old?.parts.filter { !parts.contains($0) }.map(\.id) ?? [])
        } catch {
            drop(written)
            throw error
        }
    }

    /// What is in it goes first, so that nothing of it is left behind without a name.
    func remove(_ entry: Entry) throws {
        try entry.parts.forEach { try shelf.drop($0.id) }
        let left = try shelf.entries().filter { $0.id != entry.id }
        try shelf.list(left)
        entries = left
    }

    private func drop(_ values: [UUID]) {
        for value in values {
            do { try shelf.drop(value) } catch { onNote("an old value stays in the Keychain: \(error)") }
        }
    }

    private static let turkish = Locale(identifier: "tr_TR")

    /// "https://www.Mercan.example/giris" is "mercan.example", as Safari shows it. Whatever has no dot is an app that is on this phone.
    static func place(_ typed: String, among apps: [(id: String, name: String)]) throws -> Place {
        let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { throw Trouble.noPlace }
        let same = apps.filter { $0.name.lowercased(with: turkish) == text.lowercased(with: turkish) }
        if same.count == 1 { return .app(id: same[0].id, name: same[0].name) }
        let address = text.lowercased().replacing(/^https?:\/\//, with: "")
        let host = String(address.prefix { !"/?#:".contains($0) }.trimmingPrefix("www."))
        let isHost = host.contains(".") && host.split(separator: ".", omittingEmptySubsequences: false).allSatisfy { !$0.isEmpty && $0.allSatisfy { $0.isLetter || $0.isNumber || $0 == "-" } }
        guard same.isEmpty, isHost else { throw Trouble.noSuchApp(text) }
        return .host(host)
    }
}

/// Where the vault lies. Each value for itself, and beside them the list of what there is.
struct VaultShelf {
    /// A look of his that iOS has confirmed, to read with.
    typealias Face = LAContext

    let entries: () throws -> [Vault.Entry]
    let list: ([Vault.Entry]) throws -> Void
    /// With whether it is a secret.
    let keep: (String, UUID, Bool) throws -> Void
    let value: (UUID, Face) throws -> String
    let drop: (UUID) throws -> Void
    /// Nil: he changed his mind.
    let face: @MainActor (String) async throws -> Face?

    private static func place(_ account: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.freefall.vault", kSecAttrAccount: account]
    }

    /// On this phone only, in no backup, and gone if its passcode is taken away. A password is gone, too, if somebody sets Face ID up anew.
    static func protection(isSecret: Bool) throws -> [CFString: Any] {
        guard isSecret else { return [kSecAttrAccessible: kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly] }
        guard let control = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .biometryCurrentSet, nil) else { throw Vault.Trouble.notKept }
        return [kSecAttrAccessControl: control]
    }

    private static func add(_ data: Data, _ account: String, isSecret: Bool) throws {
        let item = place(account).merging(try protection(isSecret: isSecret)) { $1 }.merging([kSecValueData: data]) { $1 }
        guard SecItemAdd(item as CFDictionary, nil) == errSecSuccess else { throw Vault.Trouble.notKept }
    }

    private static let index = "entries"

    static var keychain: VaultShelf {
        VaultShelf(
            entries: {
                var found: CFTypeRef?
                let status = SecItemCopyMatching(place(index).merging([kSecReturnData: true]) { $1 } as CFDictionary, &found)
                if status == errSecItemNotFound { return [] }
                guard status == errSecSuccess, let data = found as? Data else { throw Vault.Trouble.notKept }
                do { return try JSONDecoder().decode([Vault.Entry].self, from: data) } catch { throw Vault.Trouble.notKept }
            },
            list: { entries in
                let data = try JSONEncoder().encode(entries)
                let status = SecItemUpdate(place(index) as CFDictionary, [kSecValueData: data] as CFDictionary)
                if status == errSecItemNotFound { return try add(data, index, isSecret: false) }
                guard status == errSecSuccess else { throw Vault.Trouble.notKept }
            },
            keep: { value, id, isSecret in try add(Data(value.utf8), id.uuidString, isSecret: isSecret) },
            value: { id, face in
                var found: CFTypeRef?
                let query = place(id.uuidString).merging([kSecReturnData: true, kSecUseAuthenticationContext: face]) { $1 }
                guard SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess, let data = found as? Data else { throw Vault.Trouble.gone }
                return String(decoding: data, as: UTF8.self)
            },
            drop: { id in guard [errSecSuccess, errSecItemNotFound].contains(SecItemDelete(place(id.uuidString) as CFDictionary)) else { throw Vault.Trouble.notKept } },
            face: { why in
                do { return try await OwnerFace.look(why: why) } catch { throw Vault.Trouble.noFace }
            }
        )
    }
}
