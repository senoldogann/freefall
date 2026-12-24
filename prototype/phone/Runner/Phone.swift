import FreefallCore
import XCTest

enum PhoneError: Error {
    case nothingInFront
    case unreadable(underlying: String, triedForMs: Double)
    case unknownApp(name: String)
    case neverOpened(bundleID: String, waitedMs: Double)
    case valueNotReached(wanted: String, stoppedAt: String)
    case textDiffers(wanted: String, shown: String)
}

/// What happened to the screen after a step.
struct Settled {
    let screen: Screen
    let didChange: Bool
    let ms: Double
}

/// The eyes and hands: reads the app in front and acts on it.
@MainActor
final class Phone {
    private static let readDeadlineMs = 2_000.0
    private static let changeDeadlineMs = 1_500.0
    private static let settleDeadlineMs = 3_500.0
    private static let openDeadlineMs = 15_000.0
    private static let pollSeconds = 0.03
    /// The last key needs a moment to arrive in the field.
    private static let typingReactionSeconds = 0.08
    /// More than one full turn of a minute wheel.
    private static let mostNotches = 70

    private let apps: AppCatalog
    private let clock = ContinuousClock()

    init(apps: AppCatalog) {
        PhoneIO.prepare()
        self.apps = apps
    }

    // MARK: Reading

    /// An app that is just starting refuses for a moment, so a failed read is repeated until the deadline.
    func read() throws -> Screen {
        let start = clock.now
        while true {
            guard let front = PhoneIO.frontmostElement() else { throw PhoneError.nothingInFront }
            do {
                let root = try PhoneIO.snapshot(ofElement: front)
                return encodeScreen(app: root.label, root: node(from: root))
            } catch {
                guard elapsedMs(since: start) < Self.readDeadlineMs else {
                    throw PhoneError.unreadable(underlying: "\(error)", triedForMs: elapsedMs(since: start))
                }
                pause(seconds: Self.pollSeconds)
            }
        }
    }

    /// Waits for the first difference, then for two equal readings without a spinner. XCTest can also announce the
    /// end of animations, but that blocks for a minute on pages that never stop moving.
    func settle(after old: Screen) throws -> Settled {
        let start = clock.now
        var current = try read()
        while current == old, elapsedMs(since: start) < Self.changeDeadlineMs {
            pause(seconds: Self.pollSeconds)
            current = try read()
        }
        let didChange = current != old
        while didChange, elapsedMs(since: start) < Self.settleDeadlineMs {
            pause(seconds: Self.pollSeconds)
            let next = try read()
            if next == current, !next.isLoading, !next.items.isEmpty { break }
            current = next
        }
        return Settled(screen: current, didChange: didChange, ms: elapsedMs(since: start))
    }

    // MARK: Acting

    func bundleID(forAppNamed name: String) throws -> String {
        guard let bundleID = apps.bundleID(named: name) else { throw PhoneError.unknownApp(name: name) }
        return bundleID
    }

    func open(bundleID: String) throws -> Screen {
        try PhoneIO.launchApplication(bundleID)
        return try waitUntilFront(bundleID: bundleID)
    }

    /// Leaves every app closed and the Home Screen in front, so that measurements start equal.
    func startOver(bundleIDs: [String]) {
        for bundleID in bundleIDs {
            do { try PhoneIO.terminateApplication(bundleID) } catch { NSLog("Freefall: %@ was not running: %@", bundleID, "\(error)") }
        }
        XCUIDevice.shared.press(.home)
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 2))
    }

    func tap(_ item: Item) throws { try PhoneIO.tap(at: item.center) }

    func scroll(_ direction: Direction) throws {
        let screen = UIScreen.main.bounds
        let (low, high) = (CGPoint(x: screen.midX, y: screen.height * 0.72), CGPoint(x: screen.midX, y: screen.height * 0.28))
        try PhoneIO.drag(from: direction == .down ? low : high, to: direction == .down ? high : low)
    }

    func goBack() throws {
        let screen = UIScreen.main.bounds
        try PhoneIO.drag(from: CGPoint(x: 2, y: screen.midY), to: CGPoint(x: screen.width * 0.8, y: screen.midY))
    }

    func pressReturn() throws { try PhoneIO.typeText("\n") }

    func goHome() { XCUIDevice.shared.press(.home) }

    /// Replaces the text of a field and reads it back, because typed keys can get lost or be autocorrected.
    func type(_ text: String, into item: Item) throws {
        try tap(item)
        let start = clock.now
        while try !read().isKeyboardUp, elapsedMs(since: start) < Self.changeDeadlineMs { pause(seconds: Self.pollSeconds) }
        var shown = ""
        for _ in 0..<2 {
            let old = try fieldText(item)
            if !old.text.isEmpty { try PhoneIO.tap(at: CGPoint(x: old.frame.maxX - 6, y: old.frame.maxY - 6)) }
            try PhoneIO.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.text.count) + text)
            pause(seconds: Self.typingReactionSeconds)
            shown = try fieldText(item).text
            if item.role == .secure ? shown.count == text.count : hasSameLetters(shown, text) { return }
        }
        throw PhoneError.textDiffers(wanted: text, shown: item.role == .secure ? "(hidden)" : shown)
    }

    private func fieldText(_ item: Item) throws -> (text: String, frame: CGRect) {
        guard let front = PhoneIO.frontmostElement(), let field = try handle(of: item, below: front) else { throw PhoneError.nothingInFront }
        let value = (field.value as? String) ?? ""
        return (value == field.placeholderValue ? "" : value, field.frame)
    }

    /// Turns a wheel or slider notch by notch. Numbers tell the direction; anything else is searched upwards.
    func set(_ item: Item, to wanted: String) throws {
        guard let front = PhoneIO.frontmostElement(), var current = try handle(of: item, below: front) else {
            throw PhoneError.valueNotReached(wanted: wanted, stoppedAt: item.value)
        }
        for _ in 0..<Self.mostNotches {
            let value = (current.value as? String) ?? ""
            if isSameValue(value, wanted) { return }
            let isBelow = (firstNumber(value), firstNumber(wanted)) as? (Int, Int)
            try PhoneIO.adjustNode(current, up: isBelow.map { $0 < $1 } ?? true)
            guard let next = try handle(of: item, below: front) else { break }
            current = next
        }
        throw PhoneError.valueNotReached(wanted: wanted, stoppedAt: (current.value as? String) ?? "")
    }

    /// The live control behind an item: same kind, nearest to where the item was.
    private func handle(of item: Item, below front: NSObject) throws -> (any XCUIElementSnapshot)? {
        func collect(_ node: any XCUIElementSnapshot) -> [any XCUIElementSnapshot] {
            (roles[node.elementType] == item.role ? [node] : []) + node.children.flatMap(collect)
        }
        func gap(_ node: any XCUIElementSnapshot) -> CGFloat {
            hypot(node.frame.midX - item.center.x, node.frame.midY - item.center.y)
        }
        return collect(try PhoneIO.snapshot(ofElement: front)).min { gap($0) < gap($1) }
    }

    // MARK: Helpers

    /// A starting app is in front before it answers and before it shows anything. Both only mean "not yet"; an empty
    /// page would cost a model call.
    private func waitUntilFront(bundleID: String) throws -> Screen {
        let start = clock.now
        var isInFront = false
        while elapsedMs(since: start) < Self.openDeadlineMs {
            isInFront = PhoneIO.frontmostBundleID() == bundleID
            if isInFront, let screen = readOnce(), !screen.items.isEmpty {
                return try settle(after: Screen(app: screen.app, returnKey: nil, isLoading: false, items: [])).screen
            }
            pause(seconds: Self.pollSeconds)
        }
        // In front but without a single readable element: a game or a drawn page. The model has to know that.
        guard isInFront else { throw PhoneError.neverOpened(bundleID: bundleID, waitedMs: elapsedMs(since: start)) }
        return try read()
    }

    private func readOnce() -> Screen? {
        guard let front = PhoneIO.frontmostElement() else { return nil }
        do {
            let root = try PhoneIO.snapshot(ofElement: front)
            return encodeScreen(app: root.label, root: node(from: root))
        } catch {
            NSLog("Freefall: the app does not answer yet: %@", "\(error)")
            return nil
        }
    }

    /// Spins the run loop instead of sleeping, so that XCTest's own callbacks are not held up.
    func pause(seconds: Double) { RunLoop.current.run(until: Date(timeIntervalSinceNow: seconds)) }

    private func elapsedMs(since start: ContinuousClock.Instant) -> Double { milliseconds(clock.now - start) }
}

func milliseconds(_ duration: Duration) -> Double {
    Double(duration.components.seconds) * 1_000 + Double(duration.components.attoseconds) / 1e15
}

private let roles: [XCUIElement.ElementType: Role] = [
    .button: .button, .cell: .row, .staticText: .text, .textField: .field, .textView: .field, .secureTextField: .secure,
    .searchField: .search, .switch: .toggle, .toggle: .toggle, .slider: .slider, .link: .link, .tab: .tab,
    .image: .image, .icon: .icon, .segmentedControl: .segment, .picker: .picker, .pickerWheel: .wheel,
    .datePicker: .date, .stepper: .stepper, .menuItem: .menu,
]

private func node(from snapshot: any XCUIElementSnapshot) -> Node {
    Node(
        role: roles[snapshot.elementType],
        isKeyboard: snapshot.elementType == .keyboard,
        isSpinner: snapshot.elementType == .activityIndicator,
        label: snapshot.label,
        identifier: snapshot.identifier,
        value: (snapshot.value as? String) ?? "",
        placeholder: snapshot.placeholderValue ?? "",
        isSelected: snapshot.isSelected,
        isEnabled: snapshot.isEnabled,
        frame: snapshot.frame,
        children: snapshot.children.map(node(from:))
    )
}

private func firstNumber(_ text: String) -> Int? {
    text.split { !$0.isNumber }.first.flatMap { Int($0) }
}

/// "15", "15 o'clock" and "Saat 15" are the same hour; "05" and "5" the same minute.
private func isSameValue(_ value: String, _ wanted: String) -> Bool {
    if let a = firstNumber(value), let b = firstNumber(wanted) { return a == b }
    return value.compare(wanted, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame
}

/// Fields may format what is typed, such as spaces in a phone number, and very long values are reported cut off.
private func hasSameLetters(_ shown: String, _ wanted: String) -> Bool {
    let (a, b) = (shown.filter { $0.isLetter || $0.isNumber }, wanted.filter { $0.isLetter || $0.isNumber })
    return a == b || (a.count > 60 && b.hasPrefix(a))
}
