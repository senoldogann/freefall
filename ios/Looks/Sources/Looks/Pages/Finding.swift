import Foundation

/// How a list of the pages is searched: by the beginnings and pieces of words, in any order.
enum Finding {
    static func words(of search: String) -> [String] { plain(search).split(whereSeparator: \.isWhitespace).map(String.init) }

    /// Without capitals and Turkish letters, so that "muzik" finds "Müzik".
    static func plain(_ text: String) -> String {
        text.lowercased(with: Locale(identifier: "tr_TR")).folding(options: .diacriticInsensitive, locale: nil).replacing("ı", with: "i").replacing("’", with: "'")
    }
}
