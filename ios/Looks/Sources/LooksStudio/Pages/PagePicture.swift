#if os(macOS)
import Looks
import SwiftUI

/// A page of the settings as the phone shows it, but as long as it is instead of scrolling.
public struct PagePicture: View {
    /// The clock and the bar of iOS.
    private static let top: CGFloat = 62 + 54
    private static let bottom: CGFloat = 34

    private let sample: PageSample
    private let taste: Taste
    private let textSize: DynamicTypeSize
    private let model: Model
    public let size: CGSize

    @MainActor
    public init(sample: PageSample, taste: Taste, textSize: DynamicTypeSize, model: Model) {
        self.sample = sample
        self.taste = taste
        self.textSize = textSize
        self.model = model
        let page = sample.page.wearing(taste).dynamicTypeSize(textSize).environment(\.locale, Language.now.locale)
        size = CGSize(width: model.size.width, height: max(Survey.height(of: page, width: model.size.width) + Self.top + Self.bottom, model.size.height))
    }

    public var body: some View {
        sample.page
            .safeAreaPadding(.top, Self.top)
            .safeAreaPadding(.bottom, Self.bottom)
            .overlay(alignment: .top) { DrawnBar(bar: sample.bar).frame(height: 54).padding(.top, 62) }
            .wearing(taste)
            .frame(width: size.width, height: size.height)
            .overlay(alignment: .top) { StatusBar() }
            .overlay(alignment: .bottom) { Capsule().fill(.primary).frame(width: 150, height: 5).padding(.bottom, 8) }
            .environment(\.locale, Language.now.locale)
            .environment(\.frozenTime, Samples.time)
            .dynamicTypeSize(textSize)
    }
}

/// Stands for the bar of iOS.
private struct DrawnBar: View {
    let bar: PageSample.Bar

    var body: some View {
        HStack {
            if bar != .done, bar != .nothing { Sign(.forward).rotationEffect(.degrees(180)).frame(width: 44, height: 44).background(.card, in: .circle) }
            Spacer()
            switch bar {
            case .back, .nothing: EmptyView()
            case .done: Sign(.close).frame(width: 44, height: 44).background(.card, in: .circle)
            case .backAndSave: Sign(.check).foregroundStyle(.onDeep).frame(width: 44, height: 44).background(.deep, in: .circle)
            case .backAndAdd: Sign(.plus).frame(width: 44, height: 44).background(.card, in: .circle)
            case .backAndEdit: word(said("Düzenle", "Edit"))
            case .backAndEditing: word(said("Bitti", "Done"))
            }
        }
        .typeset(\.heading)
        .dynamicTypeSize(.large)
        .padding(.horizontal, 16)
    }

    private func word(_ text: String) -> some View { Text(text).typeset(\.body).padding(.horizontal, 16).frame(height: 44).background(.card, in: .capsule) }
}
#endif
