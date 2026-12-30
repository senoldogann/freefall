import Foundation
import Testing

@testable import Freefall

/// What tells an app for a free account (`ios/free.yml`) from the others.
@MainActor
@Suite("What the build comes with")
struct BuildTests {
    @Test("the tunnel is there if its extension is in the app")
    func tunnel() throws {
        let plugIns = URL.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: plugIns, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: plugIns) }
        #expect(!Build.holdsTunnel(nil) && !Build.holdsTunnel(plugIns))
        try FileManager.default.createDirectory(at: plugIns.appending(path: "FreefallRoute.appex"), withIntermediateDirectories: false)
        #expect(Build.holdsTunnel(plugIns))
    }

    @Test("the app of these tests is the full one")
    func full() {
        #expect(Build.hasTunnel && Build.hasWeather)
    }
}
