/// A yes that says nothing else, such as "evet, gönder". What is asked before it is done goes ahead only with the key, so whoever says this is told so at once,
/// and nobody has to think about it.
public enum Agreement {
    private static let yes: Set<String> = [
        "evet", "tamam", "olur", "onay", "onayla", "onayliyorum", "kabul", "ediyorum", "tabii", "tabi", "ki", "yap", "devam", "et", "lutfen",
        "yes", "yeah", "yep", "ok", "okay", "sure", "confirm", "approve", "do", "it", "go", "ahead", "please",
    ]

    /// `key` is what the button for yes says: its word alone is a yes, too.
    public static func isPlain(_ said: String, key: String) -> Bool {
        let words = words(in: said), ofKey = Set(Self.words(in: key))
        return !words.isEmpty && words.allSatisfy { yes.contains($0) || ofKey.contains($0) }
    }

    private static func words(in text: String) -> [String] { text.split { !$0.isLetter }.map { plain(String($0)) } }
}
