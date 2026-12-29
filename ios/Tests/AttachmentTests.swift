import Foundation
import ImageIO
import Testing
import UIKit
import UniformTypeIdentifiers

@testable import Freefall

struct AttachmentTests {
    @Test("a photo is upright, small, and carries no camera or location")
    func photo() throws {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let image = UIGraphicsImageRenderer(size: CGSize(width: 2000, height: 1000), format: format).image { context in
            context.fill(CGRect(x: 0, y: 0, width: 1000, height: 1000))
        }
        let bytes = NSMutableData()
        let writer = try #require(CGImageDestinationCreateWithData(bytes, UTType.jpeg.identifier as CFString, 1, nil))
        let tags: [CFString: Any] = [
            kCGImagePropertyOrientation: 6,
            kCGImagePropertyGPSDictionary: [kCGImagePropertyGPSLatitude: 1, kCGImagePropertyGPSLatitudeRef: "N"],
            kCGImagePropertyTIFFDictionary: [kCGImagePropertyTIFFMake: "Test camera"]
        ]
        CGImageDestinationAddImage(writer, try #require(image.cgImage), tags as CFDictionary)
        try #require(CGImageDestinationFinalize(writer))
        let photo = try Picked.photo(bytes as Data)
        let data = try #require(photo.content.pictures.first)
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let info = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
        #expect(CGImageSourceGetType(source) == UTType.jpeg.identifier as CFString)
        #expect(info[kCGImagePropertyPixelHeight] as? Int == 1568)
        #expect(info[kCGImagePropertyPixelWidth] as? Int == 784)
        #expect(info[kCGImagePropertyGPSDictionary] == nil)
        #expect((info[kCGImagePropertyTIFFDictionary] as? [CFString: Any])?[kCGImagePropertyTIFFMake] == nil)
        #expect(throws: Picked.Failure.self) { try Picked.photo(Data()) }
    }

    @MainActor @Test("only the previews left at send time go along, once")
    func draft() async throws {
        let draft = Draft()
        draft.prepare {
            (1...4).map { number in
                let data = Data([UInt8(number)])
                return Picked(preview: .photo(data), content: Attachment(pictures: [data]))
            }
        }
        while draft.tray.mode == .loading { await Task.yield() }
        #expect(draft.tray.items.count == 4)
        draft.act(.remove(1))
        #expect(draft.take()?.pictures == [Data([1]), Data([3]), Data([4])])
        #expect(draft.take() == nil && draft.tray.items.isEmpty)
    }
}
