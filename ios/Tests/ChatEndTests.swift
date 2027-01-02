import Looks
import SwiftUI
import Testing
import UIKit

/// Where the page of a chat stands once it is open. Only the layout of iOS itself shows that.
@MainActor
@Suite("The end of a chat", .serialized)
struct ChatEndTests {
    enum Page: String, CaseIterable {
        case largestLetters = "a long answer in the largest letters", bookLong = "an answer as long as a chapter", underWay = "a short request below a long answer", manyEntries = "sixty entries, some of them long"

        var letters: DynamicTypeSize { self == .largestLetters ? .accessibility5 : .large }

        var state: ChatState {
            let entries: [ChatEntry.Kind] =
                switch self {
                case .largestLetters: [.said("Planımı kur", []), steps, .told(answer(20))]
                case .bookLong: [.said("Planımı kur", []), steps, .told(answer(240))]
                case .underWay: [.said("Planımı kur", []), steps, .told(answer(120)), .said("Kısalt", []), steps]
                case .manyEntries: (1...20).flatMap { [.said("\($0). haftayı kur", []), steps, .told(answer($0 % 4 == 3 ? 40 : 1))] }
                }
            return ChatState(id: UUID(), title: "Deneme", standing: self == .underWay ? .working(.reading, since: .now) : .done, entries: entries.map { ChatEntry(at: .now, kind: $0) })
        }

        private var steps: ChatEntry.Kind { .steps([ChatStep(text: "Notlar açılıyor", doing: .opening, state: .done), ChatStep(text: "Sayfa okunuyor", doing: .reading, state: .done)]) }

        private func answer(_ parts: Int) -> String {
            (1...parts).map { "## Bölüm \($0)\n\nBu bölümde ne okunduğu ve kaç sayfa sürdüğü yazıyor; geri kalanı bir sonraki akşama kaldı." }.joined(separator: "\n\n")
        }
    }

    /// The page of a chat in a window of its own. Where it stands is asked of what iOS has drawn.
    @MainActor
    private final class Stage {
        private let window: UIWindow
        private let state: ChatState
        private let page: Page

        init(_ page: Page) throws {
            window = UIWindow(windowScene: try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first))
            (self.page, state) = (page, page.state)
            window.rootViewController = UIHostingController(rootView: view(state))
            window.isHidden = false
        }

        private func view(_ state: ChatState) -> some View {
            let composer = ComposerState(thinker: .init(name: "Sonnet 5.6", effort: nil), fullTrust: nil, tray: AttachmentTray(items: []), others: .none, listensOn: false)
            return ChatScreen(unfolded: [], state: state, composer: composer, flight: Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil)).dynamicTypeSize(page.letters)
        }

        func adds(_ kind: ChatEntry.Kind) {
            var state = state
            state.entries.append(ChatEntry(at: .now, kind: kind))
            (window.rootViewController as? UIHostingController)?.rootView = view(state)
        }

        var scroll: UIScrollView { get throws { try #require(window.firstScroll) } }

        /// How far above the field the last words or signs of the page end, once it has stood still for half a second.
        func left() async throws -> CGFloat {
            var ends: [CGFloat] = []
            while ends.count < 50, ends.count < 10 || Set(ends.suffix(5)).count > 1 {
                try await Task.sleep(for: .milliseconds(100))
                ends.append((try scroll.layer.lowest(in: window.layer) ?? -.infinity).rounded())
            }
            return try window.bounds.height - scroll.adjustedContentInset.bottom - #require(ends.last)
        }

        func close() { window.isHidden = true }
    }

    @Test("it opens at its end, and that stands right above the field", arguments: Page.allCases)
    func opens(_ page: Page) async throws {
        let stage = try Stage(page)
        defer { stage.close() }
        let left = try await stage.left()
        #expect(0..<90 ~= left)
    }

    @Test("he sees what he says, also if he has read further up")
    func says() async throws {
        let stage = try Stage(.manyEntries)
        defer { stage.close() }
        _ = try await stage.left()
        // his finger draws it far back. On a busy machine it takes a while until the page knows that there is one
        let scroll = try stage.scroll, hand = scroll.delegate
        hand?.scrollViewWillBeginDragging?(scroll)
        try await Task.sleep(for: .milliseconds(500))
        let end = scroll.contentOffset.y
        for _ in 0..<200 where scroll.contentOffset.y > end - 3_000 {
            scroll.contentOffset.y -= 300
            try await Task.sleep(for: .milliseconds(50))
        }
        hand?.scrollViewDidEndDragging?(scroll, willDecelerate: false)
        #expect(try await stage.left() < -500, "he reads there, and nothing moves him")
        stage.adds(.told("Bu arada bitti."))
        #expect(try await stage.left() < -500)
        stage.adds(.said("Bir de bunu yap", []))
        let left = try await stage.left()
        #expect(0..<90 ~= left)
    }
}

extension UIView {
    fileprivate var firstScroll: UIScrollView? {
        var views = [self]
        while !views.isEmpty {
            if let scroll = views.first(where: { $0 is UIScrollView }) { return scroll as? UIScrollView }
            views = views.flatMap(\.subviews)
        }
        return nil
    }
}

extension CALayer {
    /// Where the last words or signs in it end.
    fileprivate func lowest(in window: CALayer) -> CGFloat? {
        let inner = (sublayers ?? []).compactMap { $0.isHidden ? nil : $0.lowest(in: window) }.max()
        return inner ?? (contents == nil ? nil : convert(bounds, to: window).maxY)
    }
}
