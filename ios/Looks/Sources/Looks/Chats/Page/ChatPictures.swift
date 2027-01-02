import ImageIO
import SwiftUI

/// The pictures of chats, small enough to be drawn at once. They are made beside the main thread, and kept as long as iOS has room for them.
public enum ChatPictures {
    /// As wide as half of the largest iPhone, in its pixels.
    private static let smallSide = 720
    private static let largeSide = 3200

    // NSCache may be used from every thread, but does not say so itself
    nonisolated(unsafe) private static let small = NSCache<NSUUID, CGImage>()

    /// For a picture that is there already, so that nobody has to ask for its bytes.
    public static func keep(_ image: CGImage, for picture: ChatPicture) { small.setObject(image, forKey: picture.id as NSUUID) }

    static func kept(_ picture: ChatPicture) -> CGImage? { small.object(forKey: picture.id as NSUUID) }

    static func small(from data: Data) async -> CGImage? { await decoded(data, side: smallSide) }

    static func large(from data: Data) async -> CGImage? { await decoded(data, side: largeSide) }

    @concurrent
    private static func decoded(_ data: Data, side: Int) async -> CGImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
        let wish: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceShouldCacheImmediately: true, kCGImageSourceThumbnailMaxPixelSize: side]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, wish as CFDictionary)
    }
}

/// Pictures side by side, two in a row, each with its name below it.
struct ChatPictureGrid: View {
    let pictures: [ChatPicture]
    let load: @MainActor (ChatPicture) async -> Data?
    let open: (ChatPicture) -> Void

    var body: some View {
        Grid(alignment: .topLeading, horizontalSpacing: 8, verticalSpacing: 8) {
            ForEach(Array(stride(from: 0, to: pictures.count, by: 2)), id: \.self) { first in
                GridRow {
                    ForEach(pictures[first..<min(first + 2, pictures.count)]) { picture in
                        Button { open(picture) } label: { ChatPictureTile(picture: picture, load: load) }
                            .buttonStyle(.plain)
                            .accessibilityLabel(picture.name)
                            .accessibilityAddTraits(.isImage)
                            .accessibilityHint(localized("Büyük açar"))
                    }
                    if first + 1 == pictures.count { Color.clear.gridCellUnsizedAxes(.vertical) }
                }
            }
        }
    }
}

private struct ChatPictureTile: View {
    let picture: ChatPicture
    let load: @MainActor (ChatPicture) async -> Data?
    @Environment(\.look) private var look

    /// A whole screen of a phone would be higher than all the words around it. Its upper part says which one it is.
    private static let highest: CGFloat = 1.25

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Color.clear
                .aspectRatio(1 / min(CGFloat(picture.height) / CGFloat(max(picture.width, 1)), Self.highest), contentMode: .fit)
                .overlay(alignment: .top) { ChatPictureImage(picture: picture, load: load).scaledToFill() }
                .background(.card)
                .clipShape(look.corners[\.chip])
                .overlay { look.corners[\.chip].strokeBorder(.line, lineWidth: 0.5) }
                .modifier(ZoomsFrom(id: picture.id))
            Text(picture.name).chat(.step).lineLimit(1).truncationMode(.middle).foregroundStyle(.soft)
        }
        .contentShape(.rect)
    }
}

/// The small picture as soon as it is there.
struct ChatPictureImage: View {
    let picture: ChatPicture
    let load: @MainActor (ChatPicture) async -> Data?
    @State private var image: CGImage?
    @State private var isGone = false

    var body: some View {
        Group {
            if let image = image ?? ChatPictures.kept(picture) {
                Image(decorative: image, scale: 1).resizable()
            } else {
                Color.clear.overlay { if isGone { Sign(.picture).typeset(\.place).foregroundStyle(.soft) } }
            }
        }
        .task(id: picture.id) {
            guard ChatPictures.kept(picture) == nil else { return }
            guard let data = await load(picture), let small = await ChatPictures.small(from: data) else {
                isGone = !Task.isCancelled
                return
            }
            ChatPictures.keep(small, for: picture)
            withAnimation(.easeOut(duration: 0.2)) { image = small }
        }
    }
}

/// One picture alone on the screen. Two fingers make it larger, a finger moves it then, and iOS takes it back to where it stood when it is swiped away.
struct ChatPictureViewer: View {
    let picture: ChatPicture
    let load: @MainActor (ChatPicture) async -> Data?
    @State private var image: CGImage?
    @State private var place = Zoomed()
    @GestureState private var pinch: CGFloat = 1
    @GestureState private var drag = CGSize.zero
    @Environment(\.dismiss) private var dismiss
    @Environment(\.look) private var look

    private struct Zoomed {
        var size: CGFloat = 1
        var offset = CGSize.zero

        static let largest: CGFloat = 5
    }

    var body: some View {
        ZStack {
            Rectangle().fill(Shade(0x000000, opacity: 1).color).ignoresSafeArea()
            Group {
                if let image { Image(decorative: image, scale: 1).resizable() } else { ChatPictureImage(picture: picture, load: load) }
            }
            .aspectRatio(CGFloat(max(picture.width, 1)) / CGFloat(max(picture.height, 1)), contentMode: .fit)
            .scaleEffect(min(max(place.size * pinch, 0.6), Zoomed.largest))
            .offset(x: place.offset.width + drag.width, y: place.offset.height + drag.height)
            .accessibilityElement()
            .accessibilityLabel(picture.name)
            .accessibilityAddTraits(.isImage)
        }
        .contentShape(.rect)
        .onTapGesture(count: 2) { withAnimation(look.motion.quick) { place = place.size > 1 ? Zoomed() : Zoomed(size: 2.5) } }
        .gesture(MagnifyGesture().updating($pinch) { value, pinch, _ in pinch = value.magnification }.onEnded { value in
            let size = min(place.size * value.magnification, Zoomed.largest)
            withAnimation(look.motion.quick) { if size <= 1 { place = Zoomed() } else { place.size = size } }
        })
        .simultaneousGesture(DragGesture().updating($drag) { value, drag, _ in drag = value.translation }.onEnded { value in
            place.offset.width += value.translation.width
            place.offset.height += value.translation.height
        }, isEnabled: place.size > 1)
        .interactiveDismissDisabled(place.size > 1)
        .overlay(alignment: .topTrailing) { CornerButton(label: Label { Text(localized("Kapat")) } icon: { Sign(.close) }, name: localized("Kapat")) { dismiss() }.padding(16) }
        // on black, whatever the look is like by day
        .environment(\.colorScheme, .dark)
        .task {
            guard let data = await load(picture), let large = await ChatPictures.large(from: data) else { return }
            image = large
        }
    }
}

extension EnvironmentValues {
    /// Where a picture that is opened comes from.
    @Entry var pictureZoom: Namespace.ID?
}

private struct ZoomsFrom: ViewModifier {
    let id: ChatPicture.ID
    @Environment(\.pictureZoom) private var zoom

    func body(content: Content) -> some View {
        if let zoom { content.matchedTransitionSource(id: id, in: zoom) } else { content }
    }
}

extension View {
    /// Opens a picture large, from where it stands.
    func opensPictures(_ opened: Binding<ChatPicture?>, load: @escaping @MainActor (ChatPicture) async -> Data?) -> some View { modifier(OpeningPictures(opened: opened, load: load)) }
}

private struct OpeningPictures: ViewModifier {
    @Binding var opened: ChatPicture?
    let load: @MainActor (ChatPicture) async -> Data?
    @Namespace private var zoom

    func body(content: Content) -> some View {
        #if os(iOS)
        content
            .environment(\.pictureZoom, zoom)
            .fullScreenCover(item: $opened) { ChatPictureViewer(picture: $0, load: load).navigationTransition(.zoom(sourceID: $0.id, in: zoom)) }
        #else
        content.sheet(item: $opened) { ChatPictureViewer(picture: $0, load: load) }
        #endif
    }
}
