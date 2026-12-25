import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// Pictures on their way to the disk, packed all at once at the end. Packing them while the next ones are taken is several
/// times slower (measured 2026-12-25: 22 to 81 seconds instead of 8).
struct Album {
    struct Unwritable: Error { let file: URL }

    private var pictures: [(image: CGImage, file: URL)] = []

    mutating func add(_ image: CGImage, _ file: URL) { pictures.append((image, file)) }

    func write() async throws {
        try await withThrowingTaskGroup(of: Void.self) { group in
            for (image, file) in pictures { group.addTask { try Self.write(image, to: file) } }
            try await group.waitForAll()
        }
    }

    private static func write(_ image: CGImage, to file: URL) throws {
        guard let target = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw Unwritable(file: file) }
        CGImageDestinationAddImage(target, image, nil)
        guard CGImageDestinationFinalize(target) else { throw Unwritable(file: file) }
    }
}

/// Lays pictures of one size out in rows, a third as large.
func contactSheet(of rows: [[CGImage]]) -> CGImage? {
    guard let first = rows.first?.first, let columns = rows.map(\.count).max() else { return nil }
    let gap = 24, width = first.width / 3, height = first.height / 3
    let size = (width: columns * (width + gap) + gap, height: rows.count * (height + gap) + gap)
    guard let context = CGContext(data: nil, width: size.width, height: size.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
    context.setFillColor(gray: 0.5, alpha: 1)
    context.fill(CGRect(x: 0, y: 0, width: size.width, height: size.height))
    context.interpolationQuality = .high
    for (row, images) in rows.enumerated() {
        for (column, image) in images.enumerated() {
            context.draw(image, in: CGRect(x: gap + column * (width + gap), y: size.height - (row + 1) * (height + gap), width: width, height: height))
        }
    }
    return context.makeImage()
}
