import Foundation

/// One line of the model's answer.
public enum Action: Equatable, Sendable {
    case tap(Int)
    case type(Int, String)
    /// Brings a wheel or slider to a value.
    case set(Int, String)
    case enter
    case scroll(Direction)
    case back
    case home
    case launch(String)
    case wait
    /// The task is finished and there is nothing to tell but that.
    case done(String)
    /// The task was a question; the text is what the owner wanted to know.
    case answer(String)
    case fail(String)
}

public enum Direction: String, Codable, Sendable { case up, down }

public struct UnreadableAction: Error, Equatable {
    public let line: String
}

public func parseAction(_ line: String) throws(UnreadableAction) -> Action {
    let words = line.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: true)
    let rest = words.count > 1 ? String(words[1]) : ""
    switch words.first?.lowercased() {
    case "tap":
        guard let index = Int(rest.prefix { $0.isNumber }) else { break }
        return .tap(index)
    case "type":
        let digits = rest.prefix { $0.isNumber }
        guard let index = Int(digits), let text = quoted(rest.dropFirst(digits.count)) else { break }
        return .type(index, text)
    case "set":
        let digits = rest.prefix { $0.isNumber }
        guard let index = Int(digits), let value = quoted(rest.dropFirst(digits.count)) else { break }
        return .set(index, value)
    case "scroll":
        guard let direction = Direction(rawValue: rest.lowercased()) else { break }
        return .scroll(direction)
    case "launch":
        guard let name = quoted(rest[...]) else { break }
        return .launch(name)
    case "enter": return .enter
    case "back": return .back
    case "home": return .home
    case "wait": return .wait
    case "done": return .done(quoted(rest[...]) ?? rest)
    case "answer": return .answer(quoted(rest[...]) ?? rest)
    case "fail": return .fail(quoted(rest[...]) ?? rest)
    default: break
    }
    throw UnreadableAction(line: line)
}

private func quoted(_ text: Substring) -> String? {
    guard let open = text.firstIndex(of: "\""), let close = text.lastIndex(of: "\""), open < close else { return nil }
    return text[text.index(after: open)..<close].replacingOccurrences(of: "\\\"", with: "\"")
}
