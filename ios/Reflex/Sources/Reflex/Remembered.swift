import Foundation

/// One thing the Mac remembers about the owner, said to him.
public struct Remembered: Decodable, Identifiable, Equatable, Sendable {
    public enum Kind: String, Decodable, CaseIterable, Sendable {
        /// People, groups and places he calls otherwise than the phone does.
        case person
        case app, wish
        /// What needs no thinking any more, because it was done once.
        case habit
        /// Which apps he uses, and when.
        case usage
        /// Not true any more and soon deleted.
        case over
    }

    /// The Mac's own name for it. It gets it back when something is to be done about this.
    public let id: String
    public let kind: Kind
    public let text: String
    /// Why it is known.
    public let reason: String
    /// Nil for what can only be forgotten.
    public let isLocked: Bool?

    public init(id: String, kind: Kind, text: String, reason: String, isLocked: Bool?) {
        self.id = id
        self.kind = kind
        self.text = text
        self.reason = reason
        self.isLocked = isLocked
    }

    private enum CodingKeys: String, CodingKey {
        case id, kind, text, reason
        case isLocked = "is_locked"
    }
}

/// What the owner does about something that is remembered.
public enum Correction: Encodable, Equatable, Sendable {
    case forget(id: String)
    case change(id: String, text: String)
    case lock(id: String, isLocked: Bool)
    case forgetEverything

    private enum Key: String, CodingKey {
        case deed = "do"
        case id, text
        case isLocked = "is_locked"
    }

    public func encode(to encoder: any Encoder) throws {
        var fields = encoder.container(keyedBy: Key.self)
        switch self {
        case let .forget(id):
            try fields.encode("forget", forKey: .deed)
            try fields.encode(id, forKey: .id)
        case let .change(id, text):
            try fields.encode("change", forKey: .deed)
            try fields.encode(id, forKey: .id)
            try fields.encode(text, forKey: .text)
        case let .lock(id, isLocked):
            try fields.encode("lock", forKey: .deed)
            try fields.encode(id, forKey: .id)
            try fields.encode(isLocked, forKey: .isLocked)
        case .forgetEverything:
            try fields.encode("forget_everything", forKey: .deed)
        }
    }
}

/// What the Mac has forgotten just now. The phone clears it out of what it keeps itself.
public struct Forgotten: Decodable, Equatable, Sendable {
    /// Whatever says one of these speaks of it.
    let traces: [String]
    let isEverything: Bool

    private enum CodingKeys: String, CodingKey {
        case traces = "words"
        case isEverything = "is_everything"
    }

    /// The longest ending Turkish hangs on a name without an apostrophe, as in "annemden". What goes on for longer is
    /// another word: "Ali" is not in "alışveriş".
    private static let longestEnding = 4

    public func concerns(_ text: String) -> Bool {
        let said = words(in: text).map(\.plain)
        return isEverything || traces.contains { trace in
            let name = words(in: trace).map(\.plain)
            guard let last = name.last, said.count >= name.count else { return false }
            return (0...(said.count - name.count)).contains { start in
                said[start...].starts(with: name.dropLast()) && Self.isForm(said[start + name.count - 1], of: last)
            }
        }
    }

    private static func isForm(_ said: String, of name: String) -> Bool {
        // before an ending "ortak" is "ortağ", and "oğul" is "oğl"
        let soft: [Character: Character] = ["k": "g", "p": "b", "t": "d"]
        var stems = [name, String(name.dropLast() + name.suffix(1).map { soft[$0] ?? $0 })]
        if name.count > 3, "iu".contains(name.dropLast().suffix(1)) { stems.append(String(name.dropLast(2) + name.suffix(1))) }
        return stems.contains { said.hasPrefix($0) && said.count - $0.count <= longestEnding }
    }
}
