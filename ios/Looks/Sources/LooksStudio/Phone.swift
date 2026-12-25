#if os(macOS)
import Looks
import SwiftUI

/// The iPhones that screens are tried on.
public enum Model: String, CaseIterable, Sendable {
    /// The owner's, iPhone 17 Pro Max.
    case large
    /// iPhone 17 Pro.
    case usual

    public var size: CGSize {
        switch self {
        case .large: CGSize(width: 440, height: 956)
        case .usual: CGSize(width: 402, height: 874)
        }
    }
}

/// A screen where an iPhone shows it: below the clock and the island, above the bar for going home.
public struct Phone<Screen: View>: View {
    private let model: Model
    private let screen: Screen

    public init(_ model: Model, @ViewBuilder screen: () -> Screen) {
        self.model = model
        self.screen = screen()
    }

    public var body: some View {
        screen
            .safeAreaPadding(.top, 62)
            .safeAreaPadding(.bottom, 34)
            .frame(width: model.size.width, height: model.size.height)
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
