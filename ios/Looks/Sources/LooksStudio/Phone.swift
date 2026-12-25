#if os(macOS)
import Looks
import SwiftUI

/// A screen where an iPhone 17 Pro Max shows it: below the clock and the island, above the bar for going home.
public struct Phone<Screen: View>: View {
    public static var size: CGSize { CGSize(width: 440, height: 956) }

    @ViewBuilder let screen: Screen

    public init(@ViewBuilder screen: () -> Screen) { self.screen = screen() }

    public var body: some View {
        screen
            .safeAreaPadding(.top, 62)
            .safeAreaPadding(.bottom, 34)
            .frame(width: Self.size.width, height: Self.size.height)
            .overlay(alignment: .top) { StatusBar() }
            .overlay(alignment: .bottom) { Capsule().fill(.primary).frame(width: 150, height: 5).padding(.bottom, 8) }
            .environment(\.locale, Locale(identifier: "tr_TR"))
    }
}

private struct StatusBar: View {
    var body: some View {
        HStack {
            Text(verbatim: "09:41")
            Spacer()
            Image(systemName: "wifi")
            Image(systemName: "battery.100percent")
        }
        .font(.system(size: 17, weight: .semibold))
        .padding(.horizontal, 44)
        .frame(height: 37)
        .overlay { Capsule().fill(.black).frame(width: 126, height: 37) }
        .padding(.top, 14)
    }
}
#endif
