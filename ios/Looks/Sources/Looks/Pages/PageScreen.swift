import SwiftUI

/// A page of the settings: its title in the letters of the look, and groups below it, on the ground of the look.
///
///     PageScreen("Ses") {
///         PageGroup("Kimin sesi", note: "Dinlemek için birine dokun.") {
///             ChoiceRow("Ela", isChosen: true) { … }
///         }
///     }
///
/// Put it into a `NavigationStack`: the title moves into the bar of iOS once it is scrolled away. What belongs into that bar,
/// such as "Bitti", and alerts are added by the app from outside.
public struct PageScreen<Content: View>: View {
    private let title: String
    private let content: Content
    @State private var isTitleAway = false

    public init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                PageText(title, cut: \.pageTitle)
                    .accessibilityAddTraits(.isHeader)
                    .padding(.horizontal, PageMetrics.inset)
                    .padding(.bottom, -8)
                content
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, PageMetrics.margin)
            .padding(.top, 4)
            .padding(.bottom, 32)
        }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > PageMetrics.titleHeight } action: { isTitleAway = $1 }
        .background { Rectangle().fill(.page).ignoresSafeArea() }
        .modifier(TitledInBar(title: title, isShown: isTitleAway))
        .modifier(SwipesInTurn())
    }
}

enum PageMetrics {
    /// From the edge of the screen to a card.
    static let margin: CGFloat = 16
    /// From the edge of a card to its words.
    static let inset: CGFloat = 16
    /// Between a sign, the words and what stands at the end of a row.
    static let gap: CGFloat = 12
    static let rowHeight: CGFloat = 52
    static let titleHeight: CGFloat = 40

    /// How wide the column of the signs is, so that the words of all rows begin on one line.
    static func signWidth(at textSize: DynamicTypeSize) -> CGFloat { TextScale.size(.body, textSize).letters * 1.5 }
}

extension TypeStyle {
    /// The name of a page, in the family of what stands out in this look.
    var pageTitle: Cut { Cut(question.family, .largeTitle, .bold) }
}

/// Only one row at a time shows what a swipe offers. The Mac has that only from its next version on.
private struct SwipesInTurn: ViewModifier {
    #if os(iOS)
    func body(content: Content) -> some View { content.swipeActionsContainer() }
    #else
    func body(content: Content) -> some View { content }
    #endif
}

/// The Mac, where pictures are taken, has no such bar.
private struct TitledInBar: ViewModifier {
    let title: String
    let isShown: Bool

    #if os(iOS)
    func body(content: Content) -> some View {
        content
            // also what the way back is called on the next page
            .navigationTitle(title)
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    Text(title)
                        .typeset(\.heading)
                        .dynamicTypeSize(...DynamicTypeSize.xLarge)
                        .lineLimit(1)
                        .opacity(isShown ? 1 : 0)
                        .animation(.easeOut(duration: 0.15), value: isShown)
                        .accessibilityHidden(!isShown)
                }
            }
    }
    #else
    func body(content: Content) -> some View { content }
    #endif
}
