import Foundation

/// Numbers in words or digits, as English says them.
enum EnglishNumber {
    private static let ones = ["zero": 0, "one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9]
    private static let teens = ["ten": 10, "eleven": 11, "twelve": 12, "thirteen": 13, "fourteen": 14, "fifteen": 15, "sixteen": 16, "seventeen": 17, "eighteen": 18, "nineteen": 19]
    private static let tens = ["twenty": 20, "thirty": 30, "forty": 40, "fifty": 50, "sixty": 60, "seventy": 70, "eighty": 80, "ninety": 90]
    private static let sizes: [String: Decimal] = ["thousand": 1_000, "million": 1_000_000, "billion": 1_000_000_000]

    /// A whole number below a hundred, as a clock or a length says it: "7", "twenty five".
    static func small(_ at: Int, _ words: [String]) -> (value: Int, length: Int)? {
        guard words.indices.contains(at) else { return nil }
        let word = words[at]
        if word.first?.isNumber == true, word.allSatisfy(\.isNumber), let value = Int(word) { return (value, 1) }
        if let ten = tens[word] {
            if words.indices.contains(at + 1), let one = ones[words[at + 1]], one > 0 { return (ten + one, 2) }
            return (ten, 1)
        }
        return (teens[word] ?? ones[word]).map { ($0, 1) }
    }

    /// A number of any size, and with a fraction: "2,500" without its comma, "a hundred and fifty", "three point five".
    static func amount(_ start: Int, _ words: [String]) -> (value: Decimal, length: Int)? {
        var at = start, total = Decimal(0), group = Decimal(0), hasAny = false
        let word = { (index: Int) in words.indices.contains(index) ? words[index] : "" }
        while at < words.count {
            let next = word(at)
            if !hasAny, next == "a" || next == "an", word(at + 1) == "hundred" || sizes[word(at + 1)] != nil {
                (group, hasAny) = (1, true)
                at += 1
            } else if !hasAny, next == "a" || next == "an" {
                return (1, 1)
            } else if !hasAny, next.first?.isNumber == true, next.wholeMatch(of: /\d+(\.\d+)?/) != nil, let value = Decimal(string: next) {
                (group, hasAny) = (value, true)
                at += 1
            } else if let found = small(at, words), group.isMultiple(of: 100), !(next.first?.isNumber == true) {
                group += Decimal(found.value)
                hasAny = true
                at += found.length
            } else if next == "hundred", hasAny, group > 0, group < 100 {
                group *= 100
                at += 1
            } else if let size = sizes[next], hasAny, group > 0 {
                total += group * size
                group = 0
                at += 1
            } else if next == "and", hasAny, group.isMultiple(of: 100), small(at + 1, words) != nil {
                at += 1
            } else if next == "and", hasAny, word(at + 1) == "a", let part = ["half": "0.5", "quarter": "0.25"][word(at + 2)].flatMap({ Decimal(string: $0) }) {
                group += part
                at += 3
                break
            } else if next == "point", hasAny {
                var figures = ""
                var after = at + 1
                while let digit = ones[word(after)] ?? (word(after).count == 1 ? Int(word(after)) : nil) {
                    figures += "\(digit)"
                    after += 1
                }
                if figures.isEmpty, word(after).allSatisfy(\.isNumber) {
                    figures = word(after)
                    after += 1
                }
                guard !figures.isEmpty, let fraction = Decimal(string: "0.\(figures)") else { break }
                group += fraction
                at = after
                break
            } else {
                break
            }
        }
        return hasAny ? (total + group, at - start) : nil
    }

    /// "1,250.5". Of a fraction only what can still be told apart, as `Turkish.amount` does.
    static func written(_ value: Decimal) -> String {
        var places = 2
        var small = abs(value)
        while small > 0, small < 1, places < 9 {
            small *= 10
            places += 1
        }
        return value.formatted(.number.locale(Locale(identifier: "en_US")).precision(.fractionLength(0...places)))
    }
}

extension Decimal {
    fileprivate func isMultiple(of step: Int) -> Bool {
        var quotient = self / Decimal(step), whole = Decimal()
        NSDecimalRound(&whole, &quotient, 0, .down)
        return whole == quotient
    }
}
