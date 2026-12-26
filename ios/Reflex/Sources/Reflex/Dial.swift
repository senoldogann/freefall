import Foundation

/// A link to another app with somebody's number in it.
public enum Dial {
    private static let plain = Set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~:/?#[]@!$&'()*+,;=")

    /// Written so that `URL` takes it. What is there as %20 already stays: `URL` itself would write that a second time as soon as a letter
    /// such as ş stands somewhere else in the link.
    public static func escaped(_ link: String) -> String {
        var written = "", rest = Substring(link)
        while let first = rest.first {
            let code = rest.dropFirst().prefix(2)
            if first == "%", code.count == 2, code.allSatisfy({ $0.isASCII && $0.isHexDigit }) {
                written += rest.prefix(3)
                rest = rest.dropFirst(3)
            } else {
                written += plain.contains(first) ? String(first) : first.utf8.map { String(format: "%%%02X", $0) }.joined()
                rest = rest.dropFirst()
            }
        }
        return written
    }

    /// The number alone, without what is dialled after a pause, such as an extension.
    public static func digits(_ number: String) -> String {
        number.drop { !$0.isNumber && $0 != "+" }.prefix { !$0.isLetter && !",;#".contains($0) }.filter { $0.isASCII && ($0.isNumber || $0 == "+") }
    }

    /// Whether somebody with these names is called this, alone or among other names: "Ali" is Ali Kaya, but not Aliye.
    public static func isCalled(_ name: String, _ names: [String]) -> Bool {
        let words = { (text: String) in Set(text.lowercased(with: Locale(identifier: "tr_TR")).split { !$0.isLetter && !$0.isNumber }) }
        let wanted = words(name)
        return !wanted.isEmpty && names.contains { wanted.isSubset(of: words($0)) }
    }
}
