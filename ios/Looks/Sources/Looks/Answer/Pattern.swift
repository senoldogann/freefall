import Synchronization

/// A pattern that is compiled once. Compiling one costs far more than matching with it, and a `Regex` may not be handed from thread to thread, so
/// it never leaves its lock.
final class Pattern<Output>: Sendable {
    private let regex: Mutex<Regex<Output>>

    init(_ regex: sending Regex<Output>) { self.regex = Mutex(regex) }

    func contains<Text: StringProtocol>(_ text: Text) -> Bool where Text.SubSequence == Substring { regex.withLock { text[...].contains($0) } }

    func wholeMatch<Text: StringProtocol>(_ text: Text) -> Output? where Text.SubSequence == Substring, Output: Sendable {
        regex.withLock { text[...].wholeMatch(of: $0)?.output }
    }

    func prefixMatch<Text: StringProtocol>(_ text: Text) -> Output? where Text.SubSequence == Substring, Output: Sendable {
        regex.withLock { text[...].prefixMatch(of: $0)?.output }
    }

    func ranges<Text: StringProtocol>(in text: Text) -> [Range<String.Index>] where Text.SubSequence == Substring { regex.withLock { text[...].ranges(of: $0) } }

    func removed<Text: StringProtocol>(from text: Text) -> String where Text.SubSequence == Substring { regex.withLock { String(text[...].replacing($0, with: "")) } }
}
