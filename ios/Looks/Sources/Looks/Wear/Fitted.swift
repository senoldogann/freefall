import SwiftUI

/// Gives a drawing the shorter side of its place, so that letters, lines and signs in it can grow along.
struct Fitted<Content: View>: View {
    @ViewBuilder let content: (CGFloat) -> Content

    var body: some View {
        GeometryReader { area in
            content(min(area.size.width, area.size.height)).frame(width: area.size.width, height: area.size.height)
        }
    }
}
