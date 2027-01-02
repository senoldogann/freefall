import Foundation

/// Markdown that is still being written: what of it is finished, and how the rest looks before its signs are closed.
enum OpenMarkdown {
    /// How many bytes at the beginning are blocks that nothing can be added to. They are read the same way with what comes after them and without.
    static func finished(of text: Substring) -> Int {
        var (cut, start, isCode) = (0, 0, false)
        let all = text.utf8.count
        for line in text.utf8.split(separator: UInt8(ascii: "\n"), omittingEmptySubsequences: false) {
            let end = start + line.count + 1, isEnded = end <= all
            let words = Substring(line).drop { $0.isWhitespace }
            if words.hasPrefix("```") {
                isCode.toggle()
                if isEnded { cut = isCode ? start : end }
            } else if !isCode, isEnded, words.isEmpty {
                cut = end
            } else if !isCode, beginsBlock(words) {
                cut = start
            }
            start = end
        }
        return cut
    }

    /// Whether it is a heading or a point, as `Markdown` knows them: neither goes on with the line above.
    private static func beginsBlock(_ line: Substring) -> Bool {
        let marker = line.prefix { !$0.isWhitespace }
        guard marker.count <= 6, line[marker.endIndex...].contains(where: { !$0.isWhitespace }) else { return false }
        if ["-", "*", "+", "•", "–"].contains(marker) || marker.allSatisfy({ $0 == "#" }) { return true }
        return (2...4).contains(marker.count) && ".)".contains(marker.suffix(1)) && marker.dropLast().allSatisfy { ("0"..."9").contains($0) }
    }

    /// The same text with an end for everything that has none yet, and without signs that say nothing so far. Only its last line can have such.
    static func closed(_ text: String) -> String {
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        guard let last = lines.last, !last.allSatisfy(\.isWhitespace) else { return text }
        let above = text[..<last.startIndex], words = last.trimmingCharacters(in: .whitespaces)
        let isCode = !lines.dropLast().count { $0.drop(while: \.isWhitespace).hasPrefix("```") }.isMultiple(of: 2)
        if isCode { return words.allSatisfy { $0 == "`" } ? String(above) : text }
        // a row of a table and a fence are there once their line has ended, and a sign for a line with its first word
        guard !words.hasPrefix("|"), !words.hasPrefix("```"), words.wholeMatch(of: /#{1,6}|[-*+•–_`~>]+|\d{1,3}[.)]/) == nil else { return String(above) }
        return "\(above)\(last.prefix(while: \.isWhitespace))\(closedLine(words))"
    }

    /// Signs around words that have begun and not ended.
    private struct Open {
        let signs: ArraySlice<Character>
        /// Where the words after them begin in what is shown.
        let start: Int
    }

    private static func closedLine(_ line: String) -> String {
        let letters = Array(line)
        var shown: [Character] = [], open: [Open] = [], code: Open?
        // where the label of a link begins, and where its address does
        var label: Int?, address: Int?, brackets = 0
        var at = 0
        while at < letters.count {
            let sign = letters[at]
            let run = "`*_~".contains(sign) ? letters[at...].prefix { $0 == sign } : letters[at...at]
            let next = run.endIndex < letters.count ? letters[run.endIndex] : nil, before = at == 0 ? nil : letters[at - 1]
            at = run.endIndex
            if let begun = code {
                if sign == "`", run.count == begun.signs.count { code = nil } else if sign == "`", next == nil { break }
                shown += run
            } else if address != nil {
                shown += run
                brackets += sign == "(" ? 1 : sign == ")" ? -1 : 0
                if brackets == 0 { (label, address) = (nil, nil) }
            } else {
                switch sign {
                case "\\":
                    // whatever follows is a letter like any other
                    guard let next else { break }
                    shown += [sign, next]
                    at += 1
                case "`":
                    guard next != nil else { break }
                    shown += run
                    code = Open(signs: run, start: shown.count)
                case "*", "_", "~":
                    if before?.isWhitespace == false, let begun = open.last, begun.signs.first == sign, run.count >= begun.signs.count || next == nil {
                        // one of two signs that close it: the other one is on its way
                        guard run.count >= begun.signs.count else { break }
                        shown += run
                        open.removeLast()
                        // what is left over closes the signs around it
                        if run.count > begun.signs.count, open.last?.signs.first == sign { open.removeLast() }
                    } else if let next {
                        shown += run
                        let isApart = before.map { $0.isWhitespace || $0.isPunctuation } ?? true
                        let begins = sign == "~" ? run.count == 2 : run.count <= 3 && (isApart || sign == "*" && run.count > 1)
                        if begins, !next.isWhitespace { open.append(Open(signs: run, start: shown.count)) }
                    } else if run.count == 1, before?.isLetter == true || before?.isNumber == true {
                        shown += run
                    }
                case "[":
                    label = shown.count
                    shown += run
                case "]":
                    shown += run
                    if next == "(" { address = shown.count } else if next != nil { label = nil }
                default:
                    shown += run
                }
            }
        }
        if let label {
            // of a link only its words are shown, also once it is whole, and of a picture nothing
            if let address { shown.removeSubrange((address - 1)...) } else if shown.last == "]" { shown.removeLast() }
            if label > 0, shown[label - 1] == "!" { shown.removeSubrange((label - 1)...) } else { shown.remove(at: label) }
        }
        for begun in [code].compactMap(\.self) + open.reversed() {
            while shown.last?.isWhitespace == true { shown.removeLast() }
            if shown.count > begun.start { shown += begun.signs } else { shown.removeSubrange((begun.start - begun.signs.count)...) }
        }
        while shown.last?.isWhitespace == true { shown.removeLast() }
        return String(shown)
    }
}
