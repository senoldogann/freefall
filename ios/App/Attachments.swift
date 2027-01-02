import AVFoundation
import ImageIO
import Looks
import PDFKit
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Only this goes to the engine. A filename and a thumbnail stay in the field.
struct Attachment: Encodable, Equatable, Sendable {
    let pictures: [Data]
    /// Of a file, or what is said in a video.
    let text: String
}

struct Picked: Sendable {
    let preview: AttachmentTray.Item
    let content: Attachment
    /// What of it was left out, for the owner.
    let note: String?

    enum Failure: Error { case unreadable }

    static let side = 1568
    /// So many letters go along with a request (`LONGEST_ATTACHMENT` in mac/src/core/prompt.rs).
    static let longest = 6_000
    private static let mostPages = 20, mostScans = 4, mostScenes = 8, longestVideo = 180.0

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
        return try Picked(preview: .photo(rendered(image, 144)), content: Attachment(pictures: [jpeg], text: ""), note: nil)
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
            if item.supportedContentTypes.contains(where: { $0.conforms(to: .image) }) {
                guard let data = try await item.loadTransferable(type: Data.self) else { throw Failure.unreadable }
                photos.append(try autoreleasepool { try photo(data) })
            } else {
                guard let clip = try await item.loadTransferable(type: Clip.self) else { throw Failure.unreadable }
                photos.append(clip.picked)
            }
        }
        return photos
    }

    @concurrent static func file(_ url: URL) async throws -> [Picked] {
        guard url.startAccessingSecurityScopedResource() else { throw Failure.unreadable }
        defer { url.stopAccessingSecurityScopedResource() }
        return [try await read(url)]
    }

    static func read(_ url: URL) async throws -> Picked {
        guard let type = try url.resourceValues(forKeys: [.contentTypeKey]).contentType else { throw Failure.unreadable }
        if type.conforms(to: .pdf) { return try document(url) }
        if type.conforms(to: .movie) { return try await video(url) }
        if type.conforms(to: .text) {
            let data = try Data(contentsOf: url, options: .mappedIfSafe)
            // what an old Windows wrote in Turkish is no UTF-8
            guard let text = String(data: data, encoding: .utf8) ?? String(data: data, encoding: .windowsCP1254) else { throw Failure.unreadable }
            return try written(text, in: url, isWhole: true)
        }
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { throw Failure.unreadable }
        return try photo(source)
    }

    private static func written(_ text: String, in url: URL, isWhole: Bool) throws -> Picked {
        guard text.contains(where: { !$0.isWhitespace }) else { throw Failure.unreadable }
        // NFC preserves grapheme boundaries (UAX #29). Each Character still has at least
        // one scalar, so one extra Character suffices to tell whether the file was cut.
        let letters = String(text.prefix(longest + 1)).precomposedStringWithCanonicalMapping.unicodeScalars
        let isCut = !isWhole || letters.count > longest
        return Picked(
            preview: .file(url.lastPathComponent), content: Attachment(pictures: [], text: String(String.UnicodeScalarView(letters.prefix(longest)))),
            note: isCut ? localized("Bu dosya uzun, yalnızca başını okuyabiliyorum.") : nil
        )
    }

    private static func document(_ url: URL) throws -> Picked {
        guard let pdf = PDFDocument(url: url), !pdf.isLocked, pdf.pageCount > 0 else { throw Failure.unreadable }
        let pages = (0..<min(pdf.pageCount, mostPages)).lazy.compactMap { pdf.page(at: $0) }
        var text = ""
        for page in pages where text.count <= longest { text += (page.string ?? "") + "\n" }
        if text.contains(where: { !$0.isWhitespace }) { return try written(text, in: url, isWhole: pdf.pageCount <= mostPages) }
        // a scan has no letters, only pictures of them
        let scans = try pages.prefix(mostScans).map { page in
            try autoreleasepool { try rendered(page.thumbnail(of: CGSize(width: side, height: side), for: .cropBox), side) }
        }
        return Picked(
            preview: .file(url.lastPathComponent), content: Attachment(pictures: scans, text: ""),
            note: pdf.pageCount > mostScans ? localized("Bu taranmış belgenin yalnızca ilk \(mostScans) sayfasına bakabiliyorum.") : nil
        )
    }

    /// Some pictures spread over it and what is said in it. The video itself stays on the phone.
    static func video(_ url: URL) async throws -> Picked {
        let film = AVURLAsset(url: url)
        let length = try await film.load(.duration).seconds
        guard length.isFinite, length > 0 else { throw Failure.unreadable }
        let end = min(length, longestVideo)
        let generator = AVAssetImageGenerator(asset: film)
        generator.appliesPreferredTrackTransform = true
        generator.maximumSize = CGSize(width: side, height: side)
        var scenes: [Data] = []
        for number in 0..<mostScenes {
            let time = CMTime(seconds: end * (Double(number) + 0.5) / Double(mostScenes), preferredTimescale: 600)
            scenes.append(try rendered(UIImage(cgImage: try await generator.image(at: time).image), side))
        }
        var notes = length > longestVideo ? [localized("Bu videonun yalnızca ilk 3 dakikasına bakabiliyorum.")] : []
        var said = ""
        do {
            said = try await Ear.written(film, until: end)
        } catch {
            try Task.checkCancellation()
            notes.append(localized("Videoda söylenenleri yazıya çeviremedim, yalnızca görüntülerine bakacağım."))
        }
        return Picked(
            preview: .file(localized("Video, \(Duration.seconds(length).formatted(.time(pattern: .minuteSecond)))")),
            content: Attachment(pictures: scenes, text: said.isEmpty ? "" : "What is said in the video:\n\(said)"),
            note: notes.isEmpty ? nil : notes.joined(separator: " ")
        )
    }
}

/// A video of the library, read where iOS lays it for this one moment.
private struct Clip: Transferable {
    let picked: Picked

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { Clip(picked: try await Picked.video($0.file)) }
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
        var tray = AttachmentTray(items: items.map(\.preview))
        tray.mode = mode
        return tray
    }

    var remaining: Int { max(1, AttachmentTray.limit - items.count) }

    func take() -> Attachment? {
        defer { items = []; mode = .ready }
        return items.isEmpty ? nil : Attachment(pictures: items.flatMap(\.content.pictures), text: items.map(\.content.text).joined())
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
                guard !Task.isCancelled else { return }
                let all = AttachmentTray(items: (items + added).map(\.preview))
                guard all.fits else { return notice = localized("En fazla \(AttachmentTray.limit) fotoğraf ya da tek bir dosya veya video ekleyebilirsin.") }
                items += added
                notice = added.compactMap(\.note).first
            } catch {
                guard !Task.isCancelled else { return }
                notice = error is CameraFailure ? localized("Kamerayı açamadım. Ayarlar’dan kamera iznini kontrol et.") : localized("Eki okuyamadım. Yeniden seçmeyi dene.")
            }
        }
    }

    private enum CameraFailure: Error { case unavailable }
}

struct AttachmentPickers: ViewModifier {
    @Bindable var draft: Draft

    func body(content: Content) -> some View {
        content
            .photosPicker(isPresented: $draft.showsPhotos, selection: $draft.photos, maxSelectionCount: draft.remaining, selectionBehavior: .ordered, matching: .any(of: [.images, .videos]), preferredItemEncoding: .current)
            .onChange(of: draft.photos) { _, selected in
                guard !selected.isEmpty else { return }
                draft.photos = []
                draft.prepare { try await Picked.photos(selected) }
            }
            .fileImporter(isPresented: $draft.showsFiles, allowedContentTypes: [.image, .pdf, .plainText, .movie]) { result in
                draft.prepare { try await Picked.file(result.get()) }
            }
            .fullScreenCover(isPresented: $draft.showsCamera) {
                Camera { image in
                    draft.showsCamera = false
                    if let image { draft.prepare { [try Picked.photo(image)] } }
                }.ignoresSafeArea()
            }
            .alert("Ek", isPresented: .constant(draft.notice != nil), presenting: draft.notice) { _ in
                Button(localized("Tamam")) { draft.notice = nil }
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
