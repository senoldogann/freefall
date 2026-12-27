import SwiftUI

/// Pictures of looks for the gallery. Each is drawn once, when it is first seen, and kept: 31 living screens would stutter.
@MainActor
final class Stills {
    struct Key: Hashable {
        let look: Look.ID
        let family: Family?
        let scheme: ColorScheme
    }

    /// In points; a tile makes them a little larger or smaller.
    static let size = CGSize(width: 125, height: 150)

    private var kept: [Key: CGImage] = [:]
    private var isDrawing = false

    func known(_ key: Key) -> CGImage? { kept[key] }

    /// One after the other with a pause in between, so that a finger that scrolls does not have to wait for them. Whoever has left
    /// the screen in the meantime is not drawn.
    func drawn(_ look: Look, _ key: Key, scale: CGFloat) async throws -> CGImage? {
        while isDrawing { try await Task.sleep(for: .milliseconds(10)) }
        isDrawing = true
        defer { isDrawing = false }
        if let known = kept[key] { return known }
        let picture = draw(look, key, scale: scale)
        try await Task.sleep(for: .milliseconds(16))
        return picture
    }

    /// The part of the main screen around its stage, which stands somewhere else in every look. Without the words, or the edge
    /// would cut through them.
    @discardableResult
    func draw(_ look: Look, _ key: Key, scale: CGFloat) -> CGImage? {
        let found = Found(), screen = HomePicture.screen
        let view = HomePicture(look: look, family: key.family, state: Rehearsal.still)
            .environment(\.isStageOnly, true)
            .frame(width: Self.size.width)
            .overlayPreferenceValue(PlacedParts.self) { parts in
                GeometryReader { area in
                    let _ = found.stage = parts[.stage]?.first.map { area[$0] }
                    // with nothing inside, the reader would not be asked for its content
                    Color.clear
                }
            }
            .environment(\.colorScheme, key.scheme)
            .environment(\.locale, Locale(identifier: "tr_TR"))
        let renderer = ImageRenderer(content: view)
        renderer.scale = scale
        guard let whole = renderer.cgImage else { return nil }
        let height = Self.size.width * screen.height / screen.width
        let top = Self.top(around: found.stage, in: height)
        let picture = whole.cut(to: CGRect(x: 0, y: (top * scale).rounded(), width: Self.size.width * scale, height: Self.size.height * scale))
        kept[key] = picture
        return picture
    }

    /// Where the part begins: with the stage in its middle, but not beyond the edges of the screen.
    static func top(around stage: CGRect?, in height: CGFloat) -> CGFloat {
        min(max((stage?.midY ?? 0) - size.height / 2, 0), height - size.height)
    }

    private final class Found { var stage: CGRect? }
}

/// A look standing still. Until its picture is there, its colour is.
struct StillPicture: View {
    let look: Look
    let key: Stills.Key
    let stills: Stills
    /// With what it was made for, because a tile is used again when the filter turns light into dark.
    @State private var made: (key: Stills.Key, picture: CGImage)?
    @Environment(\.displayScale) private var scale
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        ZStack {
            look.palette.ground.shade(key.scheme, .standard).color
            if let picture {
                Image(decorative: picture, scale: scale).resizable().transition(.opacity)
            }
        }
        .task(id: key) {
            guard picture == nil, let new = try? await stills.drawn(look, key, scale: scale) else { return }
            withAnimation(.easeOut(duration: 0.2)) { made = (key, new) }
        }
    }

    private var picture: CGImage? {
        if let made, made.key == key { return made.picture }
        // a photograph does not wait
        return stills.known(key) ?? (frozenTime == nil ? nil : stills.draw(look, key, scale: scale))
    }
}

private extension CGImage {
    /// A part of it with a memory of its own; that of `cropping(to:)` keeps the whole picture alive. Nil if nothing was drawn: now and then the
    /// renderer gives back a picture that is all transparent (twice on the machines of GitHub, 2026-12-27), and that must not be kept.
    func cut(to part: CGRect) -> CGImage? {
        guard let window = cropping(to: part), let space = window.colorSpace,
              let context = CGContext(data: nil, width: window.width, height: window.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        context.draw(window, in: CGRect(x: 0, y: 0, width: window.width, height: window.height))
        // every look covers its whole ground, so one point tells
        guard let first = context.data?.assumingMemoryBound(to: UInt8.self), first[3] > 0 else { return nil }
        return context.makeImage()
    }
}
