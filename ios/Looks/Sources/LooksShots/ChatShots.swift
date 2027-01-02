import AppKit
import Looks
import LooksStudio
import SwiftUI

/// Pictures of the page of a chat in every state, `chats/<look>/<state>-<light|dark>-<13|16|largest>.png`, and a sheet of each row of them.
@MainActor
func photographChats(wearing looks: [Look], in folder: URL, language: Language) async throws {
    try Fonts.register()
    let camera = try Camera()
    for look in looks {
        let folder = folder.appending(path: look.id.rawValue)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let taste = Taste(look: look.id, family: nil, size: .system)
        let album = try Language.$rehearsed.withValue(language) {
            var album = Album()
            let samples = ChatSamples.all
            for scheme in look.scheme.map({ [$0] }) ?? [.light, .dark] {
                let isDark = scheme == .dark
                let library = try Dictionary(uniqueKeysWithValues: LibraryPages.Kind.allCases.map { kind in
                    (kind, try camera.photograph(Phone(.large) { LibraryPages.screen(kind) }, size: Model.large.size, scale: 2, isDark: isDark))
                })
                for (place, picture) in samples.flatMap(\.pictures).enumerated() {
                    if let kind = LibraryPages.Kind.matching(picture), let image = library[kind] {
                        ChatPictures.keep(image, for: picture)
                    } else {
                        let sample = samples[place % min(samples.count, 3)]
                        let screen = Phone(.large) { sample.screen.wearing(Taste(look: Look.altimeter.id, family: nil, size: .system)) }
                        ChatPictures.keep(try camera.photograph(screen.environment(\.frozenTime, Samples.time), size: Model.large.size, scale: 1, isDark: place.isMultiple(of: 2)), for: picture)
                    }
                }
                for (size, setting, model, ending) in [(13.0, DynamicTypeSize.large, Model.large, "13"), (16, .large, .large, "16"), (16, .accessibility5, .usual, "largest")] {
                    let row = try withChatTextSize(size) {
                        try samples.map { sample in
                            let view = Phone(model) { sample.screen.wearing(taste) }.environment(\.frozenTime, Samples.time).dynamicTypeSize(setting)
                            let image = try camera.photograph(view, size: model.size, scale: 2, isDark: isDark)
                            album.add(image, folder.appending(path: "\(sample.name)-\(scheme)-\(ending).png"))
                            return image
                        }
                    }
                    let half = (row.count + 1) / 2
                    if let sheet = contactSheet(of: [Array(row.prefix(half)), Array(row.dropFirst(half))]) { album.add(sheet, folder.appending(path: "all-\(scheme)-\(ending).png")) }
                }
            }
            return album
        }
        try await album.write()
    }
}

/// Plays an answer of 2,500 letters into a chat of 4 and one of 200 entries, as fast as a model sends it, and says how long the main thread was busy each time it woke up.
/// Three parts are told apart: taking in what has arrived, working out the page with its layout, and drawing. The last one is that of AppKit in a window that is never shown;
/// how long a phone takes for it only the phone can tell.
///
/// A scroll view with nothing but fifty short texts, of which the last one grows, takes 4.0 to 4.6 ms in the median and 6 ms in 95 of 100 (measured the same way on
/// 2027-01-02). So a moment in which the answer gets one line higher cannot be much faster here.
@MainActor
func measureChats(wearing look: Look) async throws {
    try Fonts.register()
    NSApplication.shared.setActivationPolicy(.prohibited)
    for rounds in [1, 50] { try await measureChat(wearing: look, after: rounds) }
}

@MainActor
private func measureChat(wearing look: Look, after rounds: Int) async throws {
    let stream = ChatSamples.stream(letters: 2500, rounds: rounds)
    let size = Model.large.size
    let host = NSHostingView(rootView: Phone(.large) { stream.screen.wearing(Taste(look: look.id, family: nil, size: .system)) })
    host.frame = CGRect(origin: .zero, size: size)
    let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    let opening = ContinuousClock().measure {
        host.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
    }
    print("\(rounds * 4) entries, opened in \(said(opening / .milliseconds(1)))")
    try await Task.sleep(for: .seconds(1))
    let resting = Wakes(of: host)
    try await Task.sleep(for: .seconds(2))
    let rest = resting.end()
    print("  at rest, when only the seconds count: \(said(rest.map(\.whole).reduce(0, +))) of work in two seconds, at most \(said(rest.map(\.whole).max() ?? 0)) at once")

    let wakes = Wakes(of: host)
    for piece in stream.pieces {
        stream.live.write(piece)
        // twelve times a second, as the service sends it
        try await Task.sleep(for: .milliseconds(83))
    }
    try await Task.sleep(for: .milliseconds(600))
    // below that nothing but the loop itself went round
    let changes = wakes.end().filter { $0.whole > 0.3 }
    guard !changes.isEmpty else { return print("  nothing was measured") }
    print("  \(stream.pieces.count) pieces, \(changes.count) changes")
    for (name, part) in [("taking in", \Wake.taking), ("body and layout", \.page), ("drawing of AppKit", \.drawing)] {
        let times = changes.map { $0[keyPath: part] }.sorted()
        print("  \(name): median \(said(times[times.count / 2])), 95 of 100 below \(said(times[times.count * 95 / 100])), worst \(said(times[times.count - 1])), above 4 ms: \(times.count { $0 > 4 })")
    }
    // it has followed the answer if nothing of it lies below what can be seen
    if let page = scrollView(in: host), let content = page.documentView {
        let left = content.frame.height + page.contentInsets.bottom - page.contentView.bounds.maxY
        print("  the end of \(Int(content.frame.height)) points is \(Int(left.rounded())) points below the page")
    }
}

private func said(_ milliseconds: Double) -> String { "\(milliseconds.formatted(.number.precision(.fractionLength(2)))) ms" }

/// The highest one: tables and the field have some of their own.
@MainActor
private func scrollView(in view: NSView) -> NSScrollView? {
    let found = view.subviews.compactMap(scrollView) + [view as? NSScrollView].compactMap(\.self)
    return found.max { $0.frame.height < $1.frame.height }
}

/// What the main thread did between waking up and sleeping again, in milliseconds.
private struct Wake {
    var taking = 0.0
    var page = 0.0
    var drawing = 0.0
    var whole: Double { taking + page + drawing }
}

@MainActor
private final class Wakes {
    private var observers: [CFRunLoopObserver] = []
    private var mark: ContinuousClock.Instant?
    private var wake = Wake()
    private var all: [Wake] = []

    init(of page: NSView) {
        add(.afterWaiting, order: -10_000_000) { ($0.mark, $0.wake) = (.now, Wake()) }
        // before Core Animation takes its turn, which is at 2,000,000
        add(.beforeWaiting, order: 1_000_000) { [weak page] wakes in
            wakes.wake.taking = wakes.lap()
            page?.layoutSubtreeIfNeeded()
            wakes.wake.page = wakes.lap()
        }
        add(.beforeWaiting, order: 10_000_000) { [weak page] wakes in
            page?.window?.displayIfNeeded()
            guard wakes.mark != nil else { return }
            wakes.wake.drawing = wakes.lap()
            wakes.all.append(wakes.wake)
            wakes.mark = nil
        }
    }

    /// The time since the last mark.
    private func lap() -> Double {
        guard let before = mark else { return 0 }
        let now = ContinuousClock.now
        mark = now
        return (now - before) / .milliseconds(1)
    }

    private func add(_ activity: CFRunLoopActivity, order: Int, then act: @escaping @MainActor (Wakes) -> Void) {
        let observer = CFRunLoopObserverCreateWithHandler(nil, activity.rawValue, true, order) { [weak self] _, _ in
            MainActor.assumeIsolated { if let self { act(self) } }
        }
        guard let observer else { return }
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
        observers.append(observer)
    }

    func end() -> [Wake] {
        for observer in observers { CFRunLoopRemoveObserver(CFRunLoopGetMain(), observer, .commonModes) }
        return all
    }
}
