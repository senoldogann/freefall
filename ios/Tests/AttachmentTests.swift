import AVFoundation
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

    private func file(_ name: String, _ data: Data) throws -> URL {
        let url = URL.temporaryDirectory.appending(path: "\(UUID().uuidString)-\(name)")
        try data.write(to: url)
        return url
    }

    /// A made-up document with one line on each page, or only a picture of nothing.
    private func document(_ lines: [String?]) throws -> URL {
        let page = CGRect(x: 0, y: 0, width: 300, height: 400)
        return try file("deneme.pdf", UIGraphicsPDFRenderer(bounds: page).pdfData { context in
            for line in lines {
                context.beginPage()
                if let line { (line as NSString).draw(in: page, withAttributes: [.font: UIFont.systemFont(ofSize: 8)]) } else { UIBezierPath(rect: page.insetBy(dx: 90, dy: 90)).fill() }
            }
        })
    }

    @Test("a document is read without anybody who looks, and he hears what of it was left out")
    func documents() async throws {
        let short = try await Picked.read(document(["Deneme faturası", "Toplam 84,50"]))
        #expect(short.content.pictures.isEmpty && short.content.text.contains("faturası") && short.content.text.contains("84,50") && short.note == nil)
        let long = try await Picked.read(document((1...21).map { "Sayfa \($0)" }))
        #expect(long.content.text.contains("Sayfa 20") && !long.content.text.contains("Sayfa 21") && long.note != nil)
        let scan = try await Picked.read(document(Array(repeating: nil, count: 5)))
        #expect(scan.content.pictures.count == 4 && scan.content.text.isEmpty && scan.note != nil)
        let note = try await Picked.read(file("not.txt", Data(String(repeating: "ş", count: Picked.longest + 1).utf8)))
        #expect(note.content.text.count == Picked.longest && note.note != nil)
        let apart = try await Picked.read(file("not.txt", Data(String(repeating: "s\u{327}", count: Picked.longest).utf8)))
        #expect(apart.content.text.unicodeScalars.count == Picked.longest && apart.note == nil)
        await #expect(throws: Picked.Failure.self) { try await Picked.read(file("bos.txt", Data(" \n".utf8))) }
    }

    @Test("text and its notice match normalizing the whole file, even when the last scalar splits a character")
    func written() async throws {
        let url = try file("sample.txt", Data())
        defer { try? FileManager.default.removeItem(at: url) }
        for blank in ["", String(repeating: " ", count: 6_002)] {
            try Data(blank.utf8).write(to: url)
            await #expect(throws: Picked.Failure.self) { try await Picked.read(url) }
        }

        func check(_ text: String) async throws {
            try Data(text.utf8).write(to: url)
            let picked = try await Picked.read(url)
            let scalars = text.precomposedStringWithCanonicalMapping.unicodeScalars
            let expected = String(scalars.prefix(6_000))
            let notice = scalars.count > 6_000 ? localized("Bu dosya uzun, yalnızca başını okuyabiliyorum.") : nil
            // String equality would also accept the decomposed spelling.
            #expect(picked.content.text.utf8.elementsEqual(expected.utf8))
            #expect(picked.note == notice)
        }

        let endings = [
            "x", "ş", "s\u{327}", "İ", "I\u{307}", "i\u{307}", "\r\n",
            "👩🏽‍💻", "🇹🇷", "\u{1100}\u{1161}\u{11A8}", "a\u{315}\u{300}", "\u{958}"
        ]
        for ending in endings {
            let width = ending.precomposedStringWithCanonicalMapping.unicodeScalars.count
            for count in 5_999...6_001 {
                try await check(String(repeating: "a", count: count - width) + ending)
            }
        }
        try await check(String(repeating: " ", count: 6_002) + "x")
        try await check(String(repeating: "ş", count: 670_000))
    }

    @Test("a 1.36 MB decomposed file gives the same first 6,000 scalars and a notice")
    func longDecomposedText() async throws {
        let line = "İğde çiçeği ve şeker.\n"
        let text = String(repeating: line.decomposedStringWithCanonicalMapping, count: 40_000)
        let url = try file("long.txt", Data(text.utf8))
        defer { try? FileManager.default.removeItem(at: url) }
        let picked = try await Picked.read(url)
        // Each line ends in a newline, so its NFC spelling is independent of the next line.
        let expected = String(String(repeating: line, count: 300).unicodeScalars.prefix(6_000))
        #expect(picked.content.text.utf8.elementsEqual(expected.utf8))
        #expect(picked.note == localized("Bu dosya uzun, yalnızca başını okuyabiliyorum."))
    }

    @Test("of a video some pictures go along, and nothing else if nobody speaks in it")
    func video() async throws {
        let url = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).mov")
        let writer = try AVAssetWriter(outputURL: url, fileType: .mov)
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 64, AVVideoHeightKey: 64])
        let frames = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil)
        writer.add(input)
        try #require(writer.startWriting())
        writer.startSession(atSourceTime: .zero)
        for second in 0..<4 {
            var frame: CVPixelBuffer?
            CVPixelBufferCreate(nil, 64, 64, kCVPixelFormatType_32BGRA, nil, &frame)
            while !input.isReadyForMoreMediaData { try await Task.sleep(for: .milliseconds(10)) }
            #expect(frames.append(try #require(frame), withPresentationTime: CMTime(value: CMTimeValue(second), timescale: 1)))
        }
        input.markAsFinished()
        await writer.finishWriting()
        let video = try await Picked.read(url)
        #expect(video.content.pictures.count == 8 && video.content.text.isEmpty && video.note == nil)
    }

    @MainActor @Test("only the previews left at send time go along, once")
    func draft() async throws {
        let draft = Draft()
        draft.prepare {
            (1...4).map { number in
                let data = Data([UInt8(number)])
                return Picked(preview: .photo(data), content: Attachment(pictures: [data], text: ""), note: nil)
            }
        }
        while draft.tray.mode == .loading { await Task.yield() }
        #expect(draft.tray.items.count == 4)
        draft.act(.remove(1))
        #expect(draft.take()?.pictures == [Data([1]), Data([3]), Data([4])])
        #expect(draft.take() == nil && draft.tray.items.isEmpty)
        for name in ["bir.pdf", "iki.pdf"] {
            draft.prepare { [Picked(preview: .file(name), content: Attachment(pictures: [], text: name), note: nil)] }
            while draft.tray.mode == .loading { await Task.yield() }
        }
        #expect(draft.tray.items == [.file("bir.pdf")] && draft.notice != nil)
    }
}
