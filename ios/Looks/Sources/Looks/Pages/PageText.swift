import SwiftUI

/// Text of a page, set like the look sets this kind of text. It grows with the text size of the owner until the longest words of
/// the pages fill a line, because iOS would break "Anımsatıcılar" anywhere. All text of one kind stops at the same size.
public struct PageText: View {
    private let text: String
    private let cut: (TypeStyle) -> Cut
    @Environment(\.look) private var look

    public init(_ text: String, _ role: KeyPath<TypeStyle, Cut>) { self.init(text) { $0[keyPath: role] } }

    init(_ text: String, cut: @escaping (TypeStyle) -> Cut) {
        self.text = text
        self.cut = cut
    }

    public var body: some View {
        Text(Self.unbroken(text)).typeset(cut(look.type)).fixedSize(horizontal: false, vertical: true).modifier(Capped(cut: cut))
    }

    /// iOS would break "Wi-Fi" at its hyphen. Word joiners on both sides keep it whole.
    static func unbroken(_ text: String) -> String { text.replacing("Wi-Fi", with: "Wi\u{2060}-\u{2060}Fi") }
}

extension View {
    /// For a sign that stands next to a `PageText` of this kind, and grows as far as it does.
    func capped(_ role: KeyPath<TypeStyle, Cut>) -> some View { modifier(Capped { $0[keyPath: role] }) }
}

/// How large the text of a page becomes at most.
struct Capped: ViewModifier {
    let cut: (TypeStyle) -> Cut
    @Environment(\.look) private var look
    @Environment(\.family) private var family

    func body(content: Content) -> some View {
        let cut = cut(look.type)
        content.dynamicTypeSize(...Self.largest(cut.style, in: family ?? cut.family))
    }

    /// Titles, names and explanations stay apart from each other also where all of them are very large. Wide letters have to stop
    /// earlier.
    static func largest(_ style: Font.TextStyle, in family: Family) -> DynamicTypeSize {
        let sizes = DynamicTypeSize.allCases
        let usual: DynamicTypeSize = switch style {
        case .largeTitle: .accessibility1
        case .headline, .body: .accessibility3
        default: .accessibility2
        }
        let steps = switch family {
        case .dots: 2
        case .wide, .mono: 1
        default: 0
        }
        return sizes[max((sizes.firstIndex(of: usual) ?? 0) - steps, 0)]
    }
}
