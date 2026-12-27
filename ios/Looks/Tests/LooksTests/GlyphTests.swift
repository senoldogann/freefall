import AppKit
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("Signs")
struct GlyphTests {
    @Test("every sign is in every set at the extreme weights and scales", arguments: GlyphSet.allCases)
    func complete(set: GlyphSet) throws {
        // `.regular` and `.black` at `.medium` are already rendered by `bolder(set:)`.
        for (weight, scale) in [(Font.Weight.ultraLight, Image.Scale.small), (.semibold, .large)] {
            for (glyph, ink) in try ink(of: set, weight, scale) { #expect(ink > 2_000, "\(glyph.name(in: set)) is empty in \(weight), \(scale)") }
        }
    }

    @Test("signs get bolder with the text next to them", arguments: GlyphSet.allCases)
    func bolder(set: GlyphSet) throws {
        let usual = try ink(of: set, .regular, .medium), black = try ink(of: set, .black, .medium)
        for ((glyph, thin), (_, bold)) in zip(usual, black) { #expect(bold > thin, "\(glyph.name(in: set)): \(thin) and \(bold)") }
    }

    /// SwiftUI's renderer now and then returns a picture with nothing on it at all (2026-12-27, on GitHub's machines). That says nothing about the
    /// signs, so it is drawn again, twice at most. A single sign that is missing is found at once.
    private func ink(of set: GlyphSet, _ weight: Font.Weight, _ scale: Image.Scale) throws -> [(Glyph, Int)] {
        for _ in 0..<2 {
            let drawn = try draw(set, weight, scale)
            if drawn.contains(where: { $0.1 > 0 }) { return drawn }
        }
        return try draw(set, weight, scale)
    }

    /// How much of its place each sign covers, from 0 to 255 for each of 1024 fields. All are drawn in one row.
    private func draw(_ set: GlyphSet, _ weight: Font.Weight, _ scale: Image.Scale) throws -> [(Glyph, Int)] {
        let row = HStack(spacing: 0) {
            ForEach(Glyph.allCases, id: \.self) { Image(decorative: $0.name(in: set), bundle: .module).frame(width: 64, height: 64) }
        }
        let renderer = ImageRenderer(content: row.font(.system(size: 30, weight: weight)).imageScale(scale))
        let width = 32 * Glyph.allCases.count
        let context = try #require(CGContext(data: nil, width: width, height: 32, bitsPerComponent: 8, bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue))
        context.draw(try #require(renderer.cgImage), in: CGRect(x: 0, y: 0, width: width, height: 32))
        let fields = UnsafeRawBufferPointer(start: try #require(context.data), count: width * 32)
        return Glyph.allCases.enumerated().map { index, glyph in
            (glyph, (0..<32).reduce(0) { sum, y in (0..<32).reduce(sum) { $0 + Int(fields[y * width + index * 32 + $1]) } })
        }
    }
}
