import Foundation
import Observation

/// One thing of a chat, in the order in which it happened. What is still being written is not among them (`LiveText`).
public struct ChatEntry: Identifiable, Hashable, Codable, Sendable {
    public enum Kind: Hashable, Codable, Sendable {
        /// What the owner said or wrote, and the pictures he added.
        case said(String, [ChatPicture])
        /// What was done until something else was to be told.
        case steps([ChatStep])
        /// What the agent tells, in Markdown.
        case told(String)
        /// That it did not work, and why.
        case failed(String)
        /// What was asked, and his answer.
        case asked(Inquiry, ChatReply)
        /// What one agent lets another know.
        case note(from: String, to: String, text: String)
    }

    public let id: UUID
    public let at: Date
    public var kind: Kind

    public init(id: UUID = UUID(), at: Date, kind: Kind) {
        self.id = id
        self.at = at
        self.kind = kind
    }
}

/// How a question ended.
public enum ChatReply: Hashable, Codable, Sendable {
    case yes, no
    /// What he wrote or said instead. It agrees to nothing.
    case words(String)
    /// The time for an answer was over, or the request was.
    case none
}

/// One step on the way.
public struct ChatStep: Identifiable, Hashable, Codable, Sendable {
    public enum State: String, Hashable, Codable, Sendable { case running, done, failed }

    public let id: UUID
    /// "X açılıyor", as `mac/src/core/narrate.rs` says it.
    public let text: String
    public let doing: Doing
    public var state: State
    /// What the agent looked at with it.
    public var picture: ChatPicture?

    public init(id: UUID = UUID(), text: String, doing: Doing, state: State, picture: ChatPicture? = nil) {
        self.id = id
        self.text = text
        self.doing = doing
        self.state = state
        self.picture = picture
    }
}

/// A picture in a chat. Its bytes are asked for only when it comes into sight (`ChatActions.picture`).
public struct ChatPicture: Identifiable, Hashable, Codable, Sendable {
    public let id: UUID
    /// What stands below it, such as "X, Profil".
    public let name: String
    public let width: Int
    public let height: Int

    public init(id: UUID = UUID(), name: String, width: Int, height: Int) {
        self.id = id
        self.name = name
        self.width = width
        self.height = height
    }
}

/// What a chat is at, for its title, the list and the island.
public enum ChatStanding: Hashable, Codable, Sendable {
    /// Nothing was asked yet.
    case new
    /// It has the screen of the phone.
    case usingPhone(since: Date)
    /// It thinks, searches the internet or waits for its helpers, and needs no screen for that.
    case working(Doing, since: Date)
    /// Another chat has the screen.
    case waitingForPhone(since: Date)
    /// Only the owner can go on.
    case asking(since: Date)
    case done, failed

    public var isUnderWay: Bool {
        switch self {
        case .usingPhone, .working, .waitingForPhone, .asking: true
        case .new, .done, .failed: false
        }
    }

    public var since: Date? {
        switch self {
        case let .usingPhone(since), let .working(_, since), let .waitingForPhone(since), let .asking(since): since
        case .new, .done, .failed: nil
        }
    }
}

/// Somebody who finds out something for a chat.
public struct ChatHelper: Identifiable, Hashable, Codable, Sendable {
    public enum State: Hashable, Codable, Sendable { case waiting, running(since: Date), done(seconds: Int), failed }

    public let id: UUID
    /// "Roma": what it is about, in one or two words.
    public let name: String
    /// What it is at, or what it has found.
    public var line: String
    public var state: State

    public init(id: UUID = UUID(), name: String, line: String, state: State) {
        self.id = id
        self.name = name
        self.line = line
        self.state = state
    }
}

/// All of one chat that changes less often than every word.
public struct ChatState: Identifiable, Equatable, Sendable {
    public let id: UUID
    public var title: String
    public var standing: ChatStanding
    public var entries: [ChatEntry]
    public var helpers: [ChatHelper]
    /// What the owner has to decide right now. `asked` takes its place among the entries once he has.
    public var question: Inquiry?
    /// He has agreed to it in words, and that takes the key.
    public var needsKey = false
    /// How the last request was done can be drawn.
    public var hasPicture = false

    public init(id: UUID, title: String, standing: ChatStanding, entries: [ChatEntry], helpers: [ChatHelper] = [], question: Inquiry? = nil) {
        self.id = id
        self.title = title
        self.standing = standing
        self.entries = entries
        self.helpers = helpers
        self.question = question
    }
}

/// The answer that is being written. It changes many times a second, so it is no part of `ChatState`: only the row that shows it follows it, and nothing else of the
/// page is worked out anew.
@MainActor
@Observable
public final class LiveText {
    /// All that was written so far, in Markdown. Empty while nothing is.
    public private(set) var text = ""
    /// Whether more may come.
    public private(set) var isWriting = false
    /// The entry that it becomes once it is whole. Under this number the page goes on showing it, and nothing of it is laid out once more.
    public private(set) var entry = ChatEntry.ID()

    public init() {}

    /// `text` is the whole of it so far, not what was added.
    public func write(_ text: String) {
        guard text != self.text || !isWriting else { return }
        self.text = text
        // whoever only asks whether something is written is not told with every word
        if !isWriting { isWriting = true }
    }

    /// The answer has become an entry, or came to nothing.
    public func clear() { (text, isWriting, entry) = ("", false, UUID()) }
}

/// A chat as the list shows it.
public struct ChatRow: Identifiable, Equatable, Sendable {
    public let id: UUID
    public var title: String
    public var standing: ChatStanding
    /// What it is at, what it asks, or how its last answer begins.
    public var line: String
    public var group: ChatGroup.ID?
    /// When something last happened in it.
    public var at: Date

    public init(id: UUID, title: String, standing: ChatStanding, line: String, group: ChatGroup.ID?, at: Date) {
        self.id = id
        self.title = title
        self.standing = standing
        self.line = line
        self.group = group
        self.at = at
    }
}

/// Chats that the owner has put together.
public struct ChatGroup: Identifiable, Hashable, Codable, Sendable {
    public enum Tint: String, CaseIterable, Hashable, Codable, Sendable { case green, blue, amber, red, pink, violet, teal, grey }

    public let id: UUID
    public var name: String
    public var glyph: Glyph
    public var tint: Tint
    public var isOpen: Bool

    public init(id: UUID = UUID(), name: String, glyph: Glyph, tint: Tint, isOpen: Bool = true) {
        self.id = id
        self.name = name
        self.glyph = glyph
        self.tint = tint
        self.isOpen = isOpen
    }
}
