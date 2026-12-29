import ImageIO
import SwiftUI

public struct AttachmentTray: Equatable, Sendable {
    public enum Item: Equatable, Sendable {
        case photo(Data)
        case file(String)
    }

    public enum Mode: Sendable { case ready, choosing, loading }
    public enum Action: Sendable { case menu, photos, camera, file, remove(Int), cancel }

    public static let limit = 4
    public var mode = Mode.ready
    public var items: [Item]

    public init(items: [Item]) { self.items = items }

    /// Some photos, or one file or video alone.
    public var fits: Bool {
        items.count <= 1 || items.count <= Self.limit && items.allSatisfy { if case .photo = $0 { true } else { false } }
    }

    var canAdd: Bool {
        if case .file = items.first { return false }
        return mode != .loading && items.count < Self.limit
    }
}

struct Attachments: View {
    let tray: AttachmentTray
    let act: (AttachmentTray.Action) -> Void
    @Environment(\.look) private var look

    var body: some View {
        switch tray.mode {
        case .choosing:
            VStack(spacing: 0) {
                choice(localized("Fotoğraf ya da video seç"), .picture, .photos)
                choice(localized("Fotoğraf çek"), .camera, .camera)
                choice(localized("Dosya seç"), .file, .file)
            }
            .padding(.vertical, 6)
            .surface(.card, in: look.corners[\.card])
            .padding(.bottom, 8)
        case .loading:
            Button { act(.cancel) } label: {
                HStack { Text(localized("Hazırlanıyor")); Sign(.close) }.frame(minHeight: 44)
            }
            .buttonStyle(.plain)
            .typeset(\.label)
            .foregroundStyle(.signalText)
            .accessibilityLabel(localized("Ek hazırlamayı iptal et"))
        case .ready:
            if !tray.items.isEmpty {
                HStack(spacing: 8) {
                    ForEach(tray.items.indices, id: \.self) { index in
                        preview(tray.items[index], index).placed(.preview)
                    }
                    Spacer(minLength: 0)
                }
                .padding(.bottom, 8)
            }
        }
    }

    private func choice(_ name: String, _ sign: Glyph, _ action: AttachmentTray.Action) -> some View {
        Button { act(action) } label: {
            HStack(spacing: 12) {
                Sign(sign).foregroundStyle(.signalText).frame(width: 32)
                Text(name).foregroundStyle(.ink).lineLimit(1).minimumScaleFactor(0.6)
            }
            .typeset(\.body)
            .padding(.horizontal, 18)
            .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .placed(.choice)
    }

    private func preview(_ item: AttachmentTray.Item, _ index: Int) -> some View {
        Button { act(.remove(index)) } label: {
            switch item {
            case let .photo(data):
                ZStack(alignment: .topTrailing) {
                    if let source = CGImageSourceCreateWithData(data as CFData, nil), let image = CGImageSourceCreateImageAtIndex(source, 0, nil) {
                        Image(decorative: image, scale: 2).resizable().scaledToFill()
                            .frame(width: 60, height: 60).clipShape(look.corners[\.chip])
                    }
                    Sign(.close).typeset(\.detail).foregroundStyle(.onDeep)
                        .frame(width: 24, height: 24).surface(.main, in: look.corners[\.chip])
                }
                .frame(width: 66, height: 66, alignment: .bottomLeading)
                .dynamicTypeSize(...DynamicTypeSize.large)
                .accessibilityLabel(localized("\(index + 1). fotoğrafı kaldır"))
            case let .file(name):
                HStack(spacing: 10) {
                    Sign(.file).foregroundStyle(.signalText)
                    Text(name).lineLimit(1).truncationMode(.middle).foregroundStyle(.ink)
                    Sign(.close).foregroundStyle(.signalText)
                }
                .typeset(\.label)
                .padding(.horizontal, 14)
                .frame(minHeight: 48)
                .surface(.control, in: look.corners[\.chip])
                .accessibilityLabel(localized("\(name) ekini kaldır"))
            }
        }
        .buttonStyle(.plain)
    }
}
