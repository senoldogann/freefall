import Reflex

/// The few words that the phone understands by itself in English: that he does not want it any more, that it is to go on, and that he only says thanks.
enum EnglishWords {
    /// The same as on the other side (`core/job.rs`), without signs.
    private static let drops: Set<String> = [
        "no", "nope", "no thanks", "no thank you", "stop", "stop it", "stop that", "cancel", "cancel it", "cancel that", "never mind", "nevermind", "forget it", "leave it", "don t", "do not", "don t do it", "don t do that", "that s enough", "enough",
    ]
    private static let calls: Set<String> = ["continue", "go on", "go ahead", "carry on", "keep going"]
    private static let around: Set<String> = ["please", "now", "can", "could", "you", "with", "it", "that", "where", "left", "off", "stopped", "from", "ok", "okay", "yes", "just"]
    private static let farewells: Set<String> = ["ok", "okay", "thanks", "thank", "you", "very", "much", "so", "a", "lot", "great", "good", "perfect", "nice", "no", "that", "s", "is", "all", "it", "bye", "goodbye", "enough", "cheers", "alright"]

    private static func words(in said: String) -> [String] { said.lowercased().split { !$0.isLetter }.map(String.init) }

    static func meaning(of said: String) -> LeftBehind {
        let words = words(in: said), text = words.joined(separator: " ")
        if drops.contains(text) { return .drop }
        guard let call = calls.first(where: { " \(text) ".contains(" \($0) ") }) else { return .other }
        let parts = Set(call.split(separator: " ").map(String.init))
        return words.allSatisfy { parts.contains($0) || around.contains($0) } ? .goOn : .other
    }

    /// Of these alone nobody makes a request. They end the conversation without an answer.
    static func isFarewell(_ said: String) -> Bool {
        let words = words(in: said)
        return !words.isEmpty && words.allSatisfy(farewells.contains) || ["stop listening", "don t listen"].contains(words.joined(separator: " "))
    }
}
