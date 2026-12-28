import Foundation

/// What he says while the line to the Mac is gone and a request of his is still there.
public enum LeftBehind: Equatable, Sendable {
    /// He does not want it any more.
    case drop
    /// It is to go on.
    case goOn
    /// Something else.
    case other

    /// The same words as on the Mac (`core/job.rs`), folded, so that "vazgec" without its Turkish letter is known too.
    private static let drops: Set<String> = ["vazgec", "vazgectim", "iptal", "iptal et", "hayir", "bos ver", "birak", "dur", "durdur", "yeter", "istemiyorum"]
    private static let around: Set<String> = [
        "devam", "et", "etsene", "edebilirsin", "edelim", "eder", "misin", "kaldigin", "kaldigimiz", "yerden", "ise", "goreve", "isine", "hadi", "haydi", "lutfen", "simdi", "sen",
    ]

    public static func meaning(of said: String) -> Self {
        let words = said.split { !$0.isLetter }.map { plain(String($0)) }
        if drops.contains(words.joined(separator: " ")) { return .drop }
        return words.contains("devam") && words.allSatisfy(around.contains) ? .goOn : .other
    }
}
