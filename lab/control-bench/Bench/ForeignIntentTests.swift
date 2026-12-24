import AppIntentsTesting
import XCTest

/// Can a test runner execute the App Intents of apps it does not own, with no screen interaction?
@MainActor
final class ForeignIntentTests: XCTestCase {
    override func setUp() { PhoneIO.disableIdleWaits() }

    func testRunsShortcutsIntentWithoutTouchingTheScreen() async throws {
        let name = "Lab \(Int(Date().timeIntervalSince1970) % 100_000)"
        let intent = IntentDefinitions(bundleIdentifier: "com.apple.shortcuts").intents["CreateFolderAction"]
            .makeIntent(name: name)
        let clock = ContinuousClock()
        for attempt in 1...3 {
            let start = clock.now
            do {
                let result = try await intent.run()
                print("BENCH_INTENT CreateFolderAction attempt=\(attempt) ok ms=\(milliseconds(clock.now - start)) result=\(result)")
            } catch {
                print("BENCH_INTENT CreateFolderAction attempt=\(attempt) failed ms=\(milliseconds(clock.now - start)) error=\(error)")
            }
        }
        let shortcuts = XCUIApplication(bundleIdentifier: "com.apple.shortcuts")
        shortcuts.launch()
        let visible = shortcuts.staticTexts[name].firstMatch.waitForExistence(timeout: 15)
        print("BENCH_INTENT folder '\(name)' visible in Shortcuts: \(visible)")
    }

    func testRunsMapsIntent() async throws {
        let intent = IntentDefinitions(bundleIdentifier: "com.apple.Maps").intents["ShowParkedCarIntent"].makeIntent()
        let clock = ContinuousClock()
        let start = clock.now
        do {
            let result = try await intent.run()
            print("BENCH_INTENT ShowParkedCarIntent ok ms=\(milliseconds(clock.now - start)) result=\(result)")
        } catch {
            print("BENCH_INTENT ShowParkedCarIntent failed ms=\(milliseconds(clock.now - start)) error=\(error)")
        }
    }
}
