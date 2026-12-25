import CoreText
import Foundation
import LooksStudio
import Testing

@testable import Looks

@Suite("The bundled letters")
struct FontTests {
    private static let bundled = Family.allCases.filter { !$0.files.isEmpty }
    private static let needed = "ABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZabcçdefgğhıijklmnoöprsştuüvyzQWXqwxÂâÎîÛûÄäÅå0123456789.,:;!?'\"’“”()-–…%°€/&@+=*#"

    @Test("have every Turkish letter in every weight", arguments: bundled)
    func letters(family: Family) throws {
        try Fonts.register()
        for file in family.files {
            let font = try #require(font(file), "\(file) is not there")
            let missing = Self.needed.filter { character in
                let units = Array(String(character).utf16)
                var glyphs = [CGGlyph](repeating: 0, count: units.count)
                return !CTFontGetGlyphsForCharacters(font, units, &glyphs, units.count)
            }
            #expect(missing.isEmpty, "\(file) lacks \(missing)")
        }
    }

    @Test("get heavier from file to file", arguments: bundled)
    func weights(family: Family) throws {
        try Fonts.register()
        let weights = try family.files.map { file in
            let traits = CTFontCopyTraits(try #require(font(file))) as NSDictionary
            return try #require(traits[kCTFontWeightTrait] as? Double)
        }
        #expect(weights == weights.sorted() && Set(weights).count == family.files.count, "\(weights)")
    }

    @Test("never make a line higher than San Francisco does", arguments: bundled)
    func heights(family: Family) throws {
        try Fonts.register()
        for file in family.files {
            let font = try #require(font(file))
            #expect(CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font) <= 100 * 1.2)
        }
    }

    @Test("count down without jumping", arguments: bundled)
    func digits(family: Family) throws {
        try Fonts.register()
        for file in family.files {
            let tabular = [kCTFontFeatureTypeIdentifierKey: kNumberSpacingType, kCTFontFeatureSelectorIdentifierKey: kMonospacedNumbersSelector]
            let descriptor = CTFontDescriptorCreateWithAttributes([kCTFontFeatureSettingsAttribute: [tabular]] as CFDictionary)
            let font = CTFontCreateCopyWithAttributes(try #require(font(file)), 100, nil, descriptor)
            let widths = "0123456789".map { digit in
                CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(string: String(digit), attributes: [.init(kCTFontAttributeName as String): font])), nil, nil, nil).rounded()
            }
            #expect(Set(widths).count == 1, "\(file): \(widths)")
        }
    }

    @Test("are small, and known to the widgets")
    func files() throws {
        let files = try FileManager.default.contentsOfDirectory(at: Fonts.folder, includingPropertiesForKeys: [.fileSizeKey]).filter { $0.pathExtension == "ttf" }
        #expect(Set(files.map { $0.deletingPathExtension().lastPathComponent }) == Set(Self.bundled.flatMap(\.files)))
        for file in files { #expect(try #require(file.resourceValues(forKeys: [.fileSizeKey]).fileSize) < 50_000, "\(file.lastPathComponent)") }
        let project = try String(contentsOf: Fonts.folder.appending(path: "../../project.yml"), encoding: .utf8)
        for file in files { #expect(project.contains("- \(file.lastPathComponent)\n"), "\(file.lastPathComponent) is not in UIAppFonts") }
        #expect(["App", "Widgets"].allSatisfy { name in project.split(separator: "\n").contains { $0.contains("sources: [\(name),") && $0.contains("Looks/Fonts") } })
    }

    @Test("follow Bold Text by one step")
    func boldText() {
        let files = Family.soft.files
        #expect(Family.file(in: files, for: .regular, isBold: false) == "FreefallSoft-Regular")
        #expect(Family.file(in: files, for: .regular, isBold: true) == "FreefallSoft-SemiBold")
        #expect(Family.file(in: files, for: .semibold, isBold: true) == "FreefallSoft-Bold")
        #expect(Family.file(in: files, for: .black, isBold: true) == "FreefallSoft-Heavy")
    }

    /// Nil if CoreText had to take another font for it.
    private func font(_ name: String) -> CTFont? {
        let font = CTFontCreateWithName(name as CFString, 100, nil)
        return CTFontCopyPostScriptName(font) as String == name ? font : nil
    }
}
