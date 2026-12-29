import AVFoundation
import ImageIO
import Looks
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Only this goes to the engine. A filename and a thumbnail stay in the field.
struct Attachment: Encodable, Equatable, Sendable {
    let pictures: [Data]
}

struct Picked: Sendable {
    let preview: AttachmentTray.Item
    let content: Attachment

    enum Failure: Error { case unreadable }

    static let side = 1568

    static func photo(_ data: Data) throws -> Picked {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { throw Failure.unreadable }
        return try photo(source)
    }

    private static func photo(_ source: CGImageSource) throws -> Picked {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { throw Failure.unreadable }
        return try photo(UIImage(cgImage: image))
    }

    static func photo(_ image: UIImage) throws -> Picked {
        let jpeg = try rendered(image, side)
        return try Picked(preview: .photo(rendered(image, 144)), content: Attachment(pictures: [jpeg]))
    }

    /// Draw pixels onto a fresh canvas. Orientation is applied here and none of the source properties are copied.
    static func rendered(_ image: UIImage, _ limit: Int) throws -> Data {
        let size = image.size
        guard size.width > 0, size.height > 0 else { throw Failure.unreadable }
        let scale = min(image.scale, CGFloat(limit) / max(size.width, size.height))
        let target = CGSize(width: max(1, (size.width * scale).rounded()), height: max(1, (size.height * scale).rounded()))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.preferredRange = .standard
        let renderer = UIGraphicsImageRenderer(size: target, format: format)
        return renderer.jpegData(withCompressionQuality: 0.8) { _ in image.draw(in: CGRect(origin: .zero, size: target)) }
    }

    @concurrent static func photos(_ items: [PhotosPickerItem]) async throws -> [Picked] {
        var photos: [Picked] = []
        for item in items {
            try Task.checkCancellation()
            guard let data = try await item.loadTransferable(type: Data.self) else { throw Failure.unreadable }
            photos.append(try autoreleasepool { try photo(data) })
        }
        return photos
    }

    @concurrent static func file(_ url: URL) async throws -> [Picked] {
        guard url.startAccessingSecurityScopedResource() else { throw Failure.unreadable }
        defer { url.stopAccessingSecurityScopedResource() }
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { throw Failure.unreadable }
        return [try photo(source)]
    }
}

@Observable @MainActor
final class Draft {
    var photos: [PhotosPickerItem] = []
    var showsPhotos = false
    var showsFiles = false
    var showsCamera = false
    var notice: String?
    private var mode = AttachmentTray.Mode.ready
    private var items: [Picked] = []
    private var preparing: Task<Void, Never>?

    var tray: AttachmentTray {
        var tray = AttachmentTray()
        tray.mode = mode
        tray.items = items.map(\.preview)
        return tray
    }

    var remaining: Int { max(1, AttachmentTray.limit - items.count) }

    func take() -> Attachment? {
        defer { items = []; mode = .ready }
        return items.isEmpty ? nil : Attachment(pictures: items.flatMap(\.content.pictures))
    }

    func act(_ action: AttachmentTray.Action) {
        let previous = mode
        mode = .ready
        switch action {
        case .menu: if previous != .choosing { mode = .choosing }
        case .photos: showsPhotos = true
        case .file: showsFiles = true
        case .camera:
            prepare {
                guard UIImagePickerController.isSourceTypeAvailable(.camera), await AVCaptureDevice.requestAccess(for: .video) else {
                    throw CameraFailure.unavailable
                }
                if !Task.isCancelled { self.showsCamera = true }
                return []
            }
        case let .remove(index): if items.indices.contains(index) { items.remove(at: index) }
        case .cancel:
            preparing?.cancel()
            preparing = nil
        }
    }

    func prepare(_ read: @escaping @MainActor () async throws -> [Picked]) {
        preparing?.cancel()
        mode = .loading
        preparing = Task {
            defer {
                if !Task.isCancelled { mode = .ready; preparing = nil }
            }
            do {
                let added = try await read()
                guard !Task.isCancelled, items.count + added.count <= AttachmentTray.limit else { return }
                items += added
            } catch {
                guard !Task.isCancelled else { return }
                notice = error is CameraFailure ? "Kamerayı açamadım. Ayarlar’dan kamera iznini kontrol et." : "Eki okuyamadım. Yeniden seçmeyi dene."
            }
        }
    }

    private enum CameraFailure: Error { case unavailable }
}

struct AttachmentPickers: ViewModifier {
    @Bindable var draft: Draft

    func body(content: Content) -> some View {
        content
            .photosPicker(isPresented: $draft.showsPhotos, selection: $draft.photos, maxSelectionCount: draft.remaining, selectionBehavior: .ordered, matching: .images, preferredItemEncoding: .current)
            .onChange(of: draft.photos) { _, selected in
                guard !selected.isEmpty else { return }
                draft.photos = []
                draft.prepare { try await Picked.photos(selected) }
            }
            .fileImporter(isPresented: $draft.showsFiles, allowedContentTypes: [.image]) { result in
                draft.prepare { try await Picked.file(result.get()) }
            }
            .fullScreenCover(isPresented: $draft.showsCamera) {
                Camera { image in
                    draft.showsCamera = false
                    if let image { draft.prepare { [try Picked.photo(image)] } }
                }.ignoresSafeArea()
            }
            .alert("Ek", isPresented: .constant(draft.notice != nil), presenting: draft.notice) { _ in
                Button("Tamam") { draft.notice = nil }
            } message: { Text($0) }
    }
}

private struct Camera: UIViewControllerRepresentable {
    let finish: (UIImage?) -> Void

    func makeCoordinator() -> Delegate { Delegate(finish) }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let camera = UIImagePickerController()
        camera.sourceType = .camera
        camera.delegate = context.coordinator
        return camera
    }

    func updateUIViewController(_ camera: UIImagePickerController, context: Context) {}

    @MainActor final class Delegate: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let finish: (UIImage?) -> Void
        init(_ finish: @escaping (UIImage?) -> Void) { self.finish = finish }
        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { finish(nil) }
        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            finish(info[.originalImage] as? UIImage)
        }
    }
}
