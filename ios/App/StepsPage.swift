import CoreTransferable
import Looks
import SwiftUI
import UniformTypeIdentifiers

/// How a request was done, as large as the screen lets it, to look at and to show to others.
struct StepsPage: View {
    let assistant: Assistant
    let turn: Turn.ID
    let close: () -> Void
    /// The picture is drawn for others with what stands on the screen.
    @Environment(\.self) private var environment
    @State private var shared: SharedPicture?

    var body: some View {
        let descent = assistant.trails.of(turn: turn)?.descent
        VStack(spacing: 16) {
            HStack {
                Button(action: close) { key(localized("Kapat")) }
                Spacer()
                if let shared {
                    ShareLink(item: shared, preview: SharePreview("Freefall", image: Image(uiImage: shared.image))) { key(localized("Paylaş")) }
                }
            }
            .buttonStyle(.plain)
            .padding(.horizontal, 20)
            if let descent { picture(of: descent) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(.black)
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .task { assistant.recount(turn) }
        // the better words come in while he looks
        .task(id: descent) { shared = descent.flatMap { SharedPicture($0, in: environment) } }
        // he may have had it forgotten meanwhile
        .onChange(of: descent == nil) { _, isGone in if isGone { close() } }
    }

    private func key(_ name: String) -> some View { Text(name).typeset(\.heading).frame(minHeight: 44).contentShape(.rect) }

    private func picture(of descent: Descent) -> some View {
        GeometryReader { room in
            let size = SharedPicture.size
            let scale = min(room.size.width / size.width, room.size.height / size.height)
            DescentPicture(descent)
                .clipShape(.rect(cornerRadius: 36))
                .scaleEffect(scale)
                .frame(width: room.size.width, height: room.size.height)
        }
        // whoever listens hears the moments one after the other, and no picture
        .accessibilityRepresentation {
            VStack {
                Text(descent.said)
                ForEach(Array(descent.moments.enumerated()), id: \.offset) { _, moment in Text(Self.spoken(moment)) }
            }
        }
    }

    static func spoken(_ moment: Descent.Moment) -> String {
        let second = moment.at.formatted(.number.precision(.fractionLength(1)).locale(Language.now.locale))
        return [localized("\(second) saniye"), moment.what, moment.more].filter { !$0.isEmpty }.joined(separator: ", ")
    }
}

/// The page's picture as a PNG of 1320 x 2868 pixels, made on the phone, with nothing in it that is not on the page.
struct SharedPicture: Transferable {
    static let size = CGSize(width: 440, height: 956)
    let png: Data
    let image: UIImage

    @MainActor
    init?(_ descent: Descent, in environment: EnvironmentValues) {
        let renderer = ImageRenderer(content: DescentPicture(descent).environment(\.self, environment))
        renderer.scale = 3
        renderer.isOpaque = true
        guard let image = renderer.uiImage, let png = image.pngData() else { return nil }
        (self.png, self.image) = (png, image)
    }

    static var transferRepresentation: some TransferRepresentation {
        DataRepresentation(exportedContentType: .png) { $0.png }.suggestedFileName("Freefall.png")
    }
}
