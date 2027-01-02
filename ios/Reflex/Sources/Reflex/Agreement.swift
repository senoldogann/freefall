/// A yes that says nothing else, such as "evet, gönder". What is asked before it is done goes ahead only with the key, so whoever says this is told so at once,
/// and nobody has to think about it.
public enum Agreement {
    private static let yes: Set<String> = [
        "evet", "tamam", "olur", "onay", "onayla", "onayliyorum", "kabul", "ediyorum", "tabii", "tabi", "ki", "yap", "devam", "et", "lutfen",
        "yes", "yeah", "yep", "ok", "okay", "sure", "confirm", "approve", "do", "it", "go", "ahead", "please",
    ]

    private static let refusals: Set<String> = ["hayir", "hayir hayir", "yok", "yok hayir", "olmaz", "istemiyorum", "no", "nope", "no thanks"]

    /// `key` is what the button for yes says: its word alone is a yes, too.
    public static func isPlain(_ said: String, key: String) -> Bool {
        let words = words(in: said), ofKey = Set(Self.words(in: key))
        return !words.isEmpty && words.allSatisfy { yes.contains($0) || ofKey.contains($0) }
    }

    /// Whether he has said no and nothing else.
    public static func isRefusal(_ said: String) -> Bool { refusals.contains(words(in: said).joined(separator: " ")) }

    private static func words(in text: String) -> [String] { text.split { !$0.isLetter }.map { plain(String($0)) } }
}
