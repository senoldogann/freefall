import AppKit
import LooksStudio
import Testing

@testable import Looks

@Suite("Every look is complete")
struct LookTests {
    private static let icons = Fonts.folder.appending(path: "../../App/Icons").standardized

    @Test("no two looks share a name")
    func names() {
        #expect(Set(Look.all.map(\.id)).count == Look.all.count)
        #expect(Set(Look.all.map(\.name)).count == Look.all.count)
    }

    @Test("a look says in one sentence what it is like", arguments: Look.all)
    func motto(look: Look) {
        #expect(look.motto.hasSuffix(".") && look.motto.count <= 60)
    }

    @Test("a look has an app icon and a picture of it", arguments: Look.all)
    func icon(look: Look) {
        let icon = Self.icons.appending(path: "\(look.iconName ?? "AppIcon").icon/icon.json")
        #expect(FileManager.default.fileExists(atPath: icon.path()), "run tools/looks/icons.py \(look.id.rawValue)")
        #expect(Bundle.module.image(forResource: "icon.\(look.id.rawValue)") != nil)
    }

    /// Where iOS takes the colours away, only the shape tells one icon from another.
    @Test("no two icons have the same layers")
    func silhouettes() throws {
        let shapes = try Look.all.map { look in
            let folder = Self.icons.appending(path: "\(look.iconName ?? "AppIcon").icon/Assets")
            return try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil).sorted { $0.path() < $1.path() }.map { try Data(contentsOf: $0) }
        }
        #expect(Set(shapes).count == shapes.count)
    }

    /// Such things follow neither the look nor what the owner chose, and a clock of its own never rests.
    @Test("no drawing brings letters, signs or clocks of its own", arguments: ["systemName:", ".font(.", ".primary", ".secondary", "TimelineView", "Timer"])
    func borrowed(word: String) throws {
        let designs = Fonts.folder.appending(path: "../Sources/Looks/Designs").standardized
        for file in try FileManager.default.subpathsOfDirectory(atPath: designs.path()) where file.hasSuffix(".swift") {
            #expect(!(try String(contentsOf: designs.appending(path: file), encoding: .utf8)).contains(word), "\(file) has \(word)")
        }
    }

    @Test("with Reduce Motion everything only fades", arguments: Look.all)
    func calm(look: Look) {
        #expect(look.motion.calmed.entrance == .fade && look.motion.calmed.wording == .fade)
        #expect(look.motion.calmed.settle == .easeInOut(duration: 0.2))
    }
}
