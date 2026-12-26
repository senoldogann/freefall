import Looks
import Testing

@testable import Looks

@Suite("The 2027 collection sits next to the first six looks")
struct CollectionTests {
    private static let first = ["altimeter", "hud", "dots", "poster", "ink", "drop"]
    private static let added = [
        "liquid", "ceramic", "obsidian", "editorial", "titanium", "sapphire", "prism", "mercury", "studio", "aurora",
        "orbit", "thumb", "strip", "glow", "tiles",
        "glacier", "vermilion", "kinetic", "lamp", "marble", "silk", "capsule", "eclipse", "sand", "hologram",
    ]

    @Test("the first six keep their names, and twenty-five more follow")
    func catalog() {
        #expect(Look.all.map(\.id.rawValue) == Self.first + Self.added)
        #expect(Look.all.count == 31)
        #expect(Look.classics.count + Look.materials.count + Look.icons.count == 31)
        #expect(Look.named("glacier").name == "Buzul")
        #expect(Look.named("hologram").name == "Hologram")
        #expect(Look.named("eclipse").name == "Güneş Tutulması")
    }
}
