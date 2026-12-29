import SwiftUI

extension CoordinateSpaceProtocol where Self == NamedCoordinateSpace {
    /// What can be seen of something that scrolls.
    static var sight: NamedCoordinateSpace { .named("sight") }
}

/// Where the lines of an answer are, so that one can say how many of them are further down.
struct LinePlaces: PreferenceKey {
    static let defaultValue: [Anchor<CGRect>] = []

    static func reduce(value: inout [Anchor<CGRect>], nextValue: () -> [Anchor<CGRect>]) { value += nextValue() }
}

extension View {
    /// At the lower edge of `Scrolling` it is there in full or not at all, so that nobody has to read half a line.
    func wholeInSight() -> some View { modifier(WholeInSight(company: 0)).anchorPreference(key: LinePlaces.self, value: .bounds) { [$0] } }

    /// The same for what stands above a list, and makes no sense without the first line of it.
    func wholeInSightWithNext() -> some View { modifier(WholeInSight(company: 88)) }
}

/// Room that `Scrolling` keeps free at its lower edge as long as there is more, to say so.
enum More {
    static let height: CGFloat = 32

    /// Whether something that ends so far below the edge is not shown. What is higher than half of the screen would never be there in full.
    static func hides(end: CGFloat, height: CGFloat, room: CGFloat) -> Bool { end > room - Self.height && height < room / 2 }

    /// How many lines are not shown. None if a very high one goes on over the edge: it says so by itself, and has to be read there.
    static func hidden(of lines: [CGRect], in room: CGFloat) -> Int {
        let isCrossed = lines.contains { $0.minY < room && $0.maxY > room - height && !hides(end: $0.maxY, height: $0.height, room: room) }
        return isCrossed ? 0 : lines.count { $0.maxY > room - height }
    }
}

private struct WholeInSight: ViewModifier {
    /// How much below it has to be there, too.
    let company: CGFloat
    /// What cannot be seen VoiceOver does not read, and it would never come to the lines further down.
    @Environment(\.accessibilityVoiceOverEnabled) private var isRead

    func body(content: Content) -> some View {
        content.visualEffect { [isRead, company] line, place in
            guard !isRead, let sight = place.bounds(of: .sight) else { return line.opacity(1) }
            let end = place.size.height + company - sight.minY
            return line.opacity(More.hides(end: end, height: place.size.height, room: sight.height) ? 0 : 1)
        }
    }
}

/// Says at the lower edge that the answer goes on.
struct MoreBelow: View {
    let lines: Int

    var body: some View {
        HStack(spacing: 6) {
            Text(localized("\(lines) satır daha"))
            Sign(.unfold)
        }
        .typeset(\.label)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .foregroundStyle(.soft)
        .frame(maxWidth: .infinity, minHeight: More.height)
        .accessibilityHidden(true)
    }
}
