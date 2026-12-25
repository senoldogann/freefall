import SwiftUI

/// Makes the fonts of the look that is worn, in the family and the weight the owner asked for.
public struct Lettering: Equatable, Sendable {
    let type: TypeStyle
    /// What the owner chose over the family of the look.
    let family: Family?
    /// Bold Text in iOS. Its own families follow by themselves, the bundled ones have to be told.
    let isBold: Bool
    let size: DynamicTypeSize

    public func font(_ role: KeyPath<TypeStyle, Cut>) -> Font { font(type[keyPath: role]) }

    public func font(_ cut: Cut) -> Font {
        #if os(iOS)
        let family = family ?? cut.family
        switch family.source {
        case let .system(design):
            return .system(cut.style, design: design, weight: cut.weight).width(family == .sanFrancisco ? cut.width : .standard)
        case .bundled:
            return .custom(file(of: family, for: cut), size: TextScale.size(cut.style, .large).letters, relativeTo: cut.style)
        }
        #else
        // the Mac has no Dynamic Type, but its pictures have to show the sizes of the phone
        return font(cut, points: TextScale.size(cut.style, size).letters)
        #endif
    }

    /// For letters that belong to a drawing and grow with it instead of with the text.
    public func font(_ cut: Cut, points: CGFloat) -> Font {
        let family = family ?? cut.family
        return switch family.source {
        case let .system(design): .system(size: points, weight: cut.weight, design: design).width(family == .sanFrancisco ? cut.width : .standard)
        case .bundled: .custom(file(of: family, for: cut), fixedSize: points)
        }
    }

    private func file(of family: Family, for cut: Cut) -> String {
        #if os(iOS)
        BundledFonts.prepare(family)
        #endif
        return Family.file(in: family.files, for: cut.weight, isBold: isBold)
    }
}

public extension EnvironmentValues {
    var lettering: Lettering { Lettering(type: look.type, family: family, isBold: legibilityWeight == .bold, size: dynamicTypeSize) }
}

public extension View {
    /// Sets text the way the look sets this kind of text. Signs next to it take its size and weight.
    func typeset(_ role: KeyPath<TypeStyle, Cut>) -> some View { modifier(TypesettingByRole(role: role)) }

    /// For the few places where a drawing needs type of its own.
    func typeset(_ cut: Cut) -> some View { modifier(Typesetting(cut: cut)) }
}

private struct TypesettingByRole: ViewModifier {
    let role: KeyPath<TypeStyle, Cut>
    @Environment(\.look) private var look

    func body(content: Content) -> some View { content.modifier(Typesetting(cut: look.type[keyPath: role])) }
}

private struct Typesetting: ViewModifier {
    let cut: Cut
    @Environment(\.lettering) private var lettering

    func body(content: Content) -> some View {
        content
            .font(lettering.font(cut))
            .tracking(cut.tracking)
            .textCase(cut.isUppercase ? .uppercase : nil)
            #if os(macOS)
            .lineHeight(.exact(points: TextScale.size(cut.style, lettering.size).line))
            #endif
    }
}
