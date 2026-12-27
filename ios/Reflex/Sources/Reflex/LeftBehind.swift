import Foundation

/// What he says while the line to the Mac is gone and a request of his is still there.
public enum LeftBehind: Equatable, Sendable {
    /// He does not want it any more.
    case drop
    /// It is to go on.
    case goOn
    /// Something else.
    case other

    /// The same words as on the Mac (`core/job.rs`).
    private static let drops: Set<String> = ["vazgeç", "vazgeçtim", "iptal", "iptal et", "hayır", "boş ver", "bırak", "dur", "durdur", "yeter", "istemiyorum"]
    private static let around: Set<String> = [
        "devam", "et", "etsene", "edebilirsin", "edelim", "eder", "misin", "kaldığın", "kaldığımız", "yerden", "işe", "göreve", "işine", "hadi", "haydi", "lütfen", "şimdi", "sen",
    ]

    public static func meaning(of said: String) -> Self {
        let words = said.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter }.map(String.init)
        if drops.contains(words.joined(separator: " ")) { return .drop }
        return words.contains("devam") && words.allSatisfy(around.contains) ? .goOn : .other
    }
}
