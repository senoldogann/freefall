import Foundation

/// The pages behind "Hafıza".
public enum MemoryPlace: Hashable, Sendable {
    /// One thing that is remembered, as it was when it was touched.
    case entry(MemoryEntry)
    /// All of one kind.
    case kind(MemoryKind)
    case forgetting
}

/// What something that is remembered is about, in the order of the page.
public enum MemoryKind: CaseIterable, Hashable, Sendable {
    case person, app, wish, habit, usage
    /// Not true any more and soon deleted.
    case over

    var title: String {
        switch self {
        case .person: "Kişiler ve yerler"
        case .app: "Uygulamalar"
        case .wish: "Sana dair"
        case .habit: "Öğrendiğim işler"
        case .usage: "Telefonu kullanışın"
        case .over: "Artık geçerli değil"
        }
    }

    /// The name of the page of one of them.
    var single: String {
        switch self {
        case .person: "Kişi ya da yer"
        case .app: "Uygulama"
        case .wish: "Sana dair"
        case .habit: "Öğrendiğim iş"
        case .usage: "Kullanım"
        case .over: "Eski bilgi"
        }
    }

    /// Only where the rows do not say it themselves.
    var note: String? {
        switch self {
        case .person, .wish: nil
        case .app: "Başka bir şey demezsen bunları kullanırım."
        case .habit: "Benzerini söylediğinde düşünmeden, hemen yaparım."
        case .usage: "Yalnızca son dört haftada neyi ne zaman açtığını sayarım; banka, sağlık ve parola uygulamaları hariç."
        case .over: "30 gün sonra kendiliğinden silinir."
        }
    }
}

/// One thing that is remembered.
public struct MemoryEntry: Identifiable, Hashable, Sendable {
    public let id: String
    public let kind: MemoryKind
    public let text: String
    /// Why it is known.
    let reason: String
    /// Nil for what can only be forgotten.
    public let isLocked: Bool?

    public init(id: String, kind: MemoryKind, text: String, reason: String, isLocked: Bool?) {
        self.id = id
        self.kind = kind
        self.text = text
        self.reason = reason
        self.isLocked = isLocked
    }

    /// Something that was learned by doing it. The Mac tells what is different every time as "…", with an ending where it has one.
    public static func habit(id: String, pattern: String, reason: String) -> MemoryEntry {
        MemoryEntry(id: id, kind: .habit, text: readable(pattern), reason: reason, isLocked: nil)
    }

    /// "WhatsApp'tan …'ye … yaz" is "WhatsApp'tan birine mesaj yaz". Whatever else is open stays open.
    static func readable(_ pattern: String) -> String {
        guard pattern.hasSuffix(" yaz") else { return pattern }
        return pattern.replacing("…'ye …", with: "birine mesaj").replacing("…'ye", with: "birine")
    }
}

/// How it is with one entry whose page is open.
public enum MemoryStanding: Hashable, Sendable {
    case there
    /// Without the Mac nothing can be changed.
    case macAway
    /// The Mac does not have it any more.
    case gone
}

/// All that the page "Hafıza" shows, as a plain value.
public struct MemoryState: Equatable, Sendable {
    /// Without the Mac this is what it told last, and nothing can be changed.
    public var isMacThere: Bool
    /// The newest of each kind first.
    public var entries: [MemoryEntry]
    /// What the owner looks for. Empty shows everything.
    public var search: String

    public init(isMacThere: Bool, entries: [MemoryEntry], search: String) {
        self.isMacThere = isMacThere
        self.entries = entries
        self.search = search
    }

    var isSearching: Bool { !Self.words(of: search).isEmpty }

    /// Everything in which all words he looks for begin or stand somewhere, in the sentence or in its reason.
    var found: [MemoryEntry] {
        let words = Self.words(of: search)
        guard !words.isEmpty else { return entries }
        return entries.filter { entry in
            let text = Self.plain("\(entry.text) \(entry.reason)")
            return words.allSatisfy(text.contains)
        }
    }

    /// Only the kinds that have something in them.
    static func chapters(of entries: [MemoryEntry]) -> [(kind: MemoryKind, entries: [MemoryEntry])] {
        let groups = Dictionary(grouping: entries, by: \.kind)
        return MemoryKind.allCases.compactMap { kind in groups[kind].map { (kind, $0) } }
    }

    /// How many of a kind the first page shows. For one or two more there is no need of another page.
    static func firsts(of entries: [MemoryEntry]) -> [MemoryEntry] { entries.count <= 7 ? entries : Array(entries.prefix(5)) }

    private static func words(of search: String) -> [String] { plain(search).split(whereSeparator: \.isWhitespace).map(String.init) }

    /// Without capitals and Turkish letters, so that "muzik" finds "Müzik".
    private static func plain(_ text: String) -> String {
        text.lowercased(with: Locale(identifier: "tr_TR")).folding(options: .diacriticInsensitive, locale: nil).replacing("ı", with: "i").replacing("’", with: "'")
    }
}

/// What the owner can do about one thing that is remembered, in a list and on its own page. The app asks before it forgets
/// something that is locked.
@MainActor
public struct MemoryActions {
    let setLocked: (MemoryEntry, Bool) -> Void
    let forget: (MemoryEntry) -> Void

    public init(setLocked: @escaping (MemoryEntry, Bool) -> Void, forget: @escaping (MemoryEntry) -> Void) {
        self.setLocked = setLocked
        self.forget = forget
    }

    /// For a picture, which nobody can press.
    public static let none = MemoryActions(setLocked: { _, _ in }, forget: { _ in })
}
