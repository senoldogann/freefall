/// What nobody is to decide: "yazı tura at", "zar at", "1 ile 10 arasında bir sayı söyle".
public enum Chance: Equatable, Sendable {
    case coin, dice
    case number(ClosedRange<Int>)

    init?(_ all: [Word], isQuestion: Bool) {
        let said = all.filter { !["bir", "rastgele", "benim", "icin"].contains($0.plain) }
        guard let last = said.last?.plain else { return nil }
        let isWanted = Verb.is(last, among: ["at", "sec", "soyle", "tut", "ver"], isQuestion: isQuestion)
        switch said.dropLast().map(\.plain) {
        case ["yazi", "tura"], ["yazi", "mi", "tura"]:
            guard isWanted else { return nil }
            self = .coin
        case ["zar"], ["zari"]:
            guard isWanted else { return nil }
            self = .dice
        case let words where isWanted && words.suffix(1) == ["sayi"]:
            // "1 ile 10 arasında bir sayı", "1'le 10 arasından sayı"
            guard let end = all.firstIndex(where: { ["arasinda", "arasindan"].contains($0.plain) }), words.count - 1 == words.firstIndex(where: { $0.hasPrefix("aras") }).map({ $0 + 1 }) else { return nil }
            let between = all[..<end].filter { !["ile", "rastgele"].contains($0.plain) }
            guard let low = Amount(at: 0, in: between), let high = Amount(at: low.length, in: between), low.length + high.length == between.count,
                  let from = Int("\(low.value)"), let to = Int("\(high.value)"), from < to else { return nil }
            self = .number(from...to)
        default: return nil
        }
    }
}
