import XCTest

struct CapturedScreen: Encodable {
    let name: String
    let language: String
    let nodes: Int
    let text: String
    let screen: ScreenText
}

/// Saves real iOS screens as model input, in English and Turkish.
@MainActor
final class CaptureScreensTests: XCTestCase {
    private struct Stop {
        let name: String
        let bundleID: String
        /// Accessibility labels to tap, in order, before capturing. One path per language.
        let path: [String: [String]]
    }

    private static let stops: [Stop] = [
        Stop(name: "settings_root", bundleID: "com.apple.Preferences", path: ["en": [], "tr": []]),
        Stop(name: "settings_general", bundleID: "com.apple.Preferences", path: ["en": ["General"], "tr": ["Genel"]]),
        Stop(name: "settings_accessibility", bundleID: "com.apple.Preferences", path: ["en": ["Accessibility"], "tr": ["Erişilebilirlik"]]),
        Stop(name: "calendar_day", bundleID: "com.apple.mobilecal", path: ["en": [], "tr": []]),
        Stop(name: "contacts_list", bundleID: "com.apple.MobileAddressBook", path: ["en": [], "tr": []]),
        Stop(name: "reminders_home", bundleID: "com.apple.reminders", path: ["en": [], "tr": []]),
        Stop(name: "maps_home", bundleID: "com.apple.Maps", path: ["en": [], "tr": []]),
        Stop(name: "safari_start", bundleID: "com.apple.mobilesafari", path: ["en": [], "tr": []]),
    ]

    /// First-run sheets hide the real screen; their button differs per language.
    private static let welcomeButtons = ["Continue", "Devam", "Sürdür"]

    override func setUp() { PhoneIO.disableIdleWaits() }

    func testCaptureEnglish() throws { try capture(language: "en", locale: "en_US") }
    func testCaptureTurkish() throws { try capture(language: "tr", locale: "tr_TR") }

    private func capture(language: String, locale: String) throws {
        for stop in Self.stops {
            let app = XCUIApplication(bundleIdentifier: stop.bundleID)
            app.launchArguments = ["-AppleLanguages", "(\(language))", "-AppleLocale", locale]
            app.launch()
            var settled = try settle(app, bundleID: stop.bundleID, deadlineMs: 6_000)
            if let welcome = settled.screen.items.first(where: { Self.welcomeButtons.contains($0.label) }) {
                report(settled, name: stop.name + "_welcome", language: language)
                try PhoneIO.tap(at: CGPoint(x: welcome.centerX, y: welcome.centerY), holdSeconds: 0.02)
                Thread.sleep(forTimeInterval: 0.6)
                settled = try settle(app, bundleID: stop.bundleID, deadlineMs: 6_000)
            }
            for label in stop.path[language] ?? [] {
                let target = try XCTUnwrap(settled.screen.items.first { $0.label == label }, "\(label) not on \(stop.name)")
                try PhoneIO.tap(at: CGPoint(x: target.centerX, y: target.centerY), holdSeconds: 0.02)
                Thread.sleep(forTimeInterval: 0.6)
                settled = try settle(app, bundleID: stop.bundleID, deadlineMs: 6_000)
            }
            report(settled, name: stop.name, language: language)
        }
    }

    private func report(_ settled: Settled, name: String, language: String) {
        let captured = CapturedScreen(
            name: name, language: language, nodes: settled.nodes, text: render(settled.screen), screen: settled.screen
        )
        guard let json = try? JSONEncoder().encode(captured) else { return XCTFail("cannot encode \(name)") }
        print("SCREEN " + String(decoding: json, as: UTF8.self))
        print("SETTLED \(name)/\(language) ms=\(Int(settled.ms)) reads=\(settled.reads) stable=\(settled.isStable)")
    }
}
