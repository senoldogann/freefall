import SwiftUI

/// iOS lets nobody swipe back from a page whose bar is hidden, such as ours with a key of its own in the place of the bar. Put behind such a page, this lets him.
/// Nothing in SwiftUI does that (seen with iOS 27.2 on 2027-01-02, and told in https://developer.apple.com/forums/thread/745986).
struct SwipeBack: UIViewControllerRepresentable {
    func makeUIViewController(context _: Context) -> Keeper { Keeper() }

    func updateUIViewController(_: Keeper, context _: Context) {}

    final class Keeper: UIViewController {
        /// One swipe begins at the edge, the other one anywhere on the page.
        private var doors: [Door] = []

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            guard doors.isEmpty, let navigationController else { return }
            doors = [navigationController.interactivePopGestureRecognizer, navigationController.interactiveContentPopGestureRecognizer].compactMap(\.self).map { Door(of: $0, in: navigationController) }
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            // he may let go of the page halfway, and then it stays
            guard let transitionCoordinator else { return close() }
            transitionCoordinator.animate(alongsideTransition: nil) { [weak self] transition in if !transition.isCancelled { self?.close() } }
        }

        private func close() {
            for door in doors { door.close() }
            doors = []
        }
    }

    /// Takes the place of the one that iOS asks about a swipe, and lets it begin. That one turns every touch away where there is no bar, by a question of its own that is not put to us.
    private final class Door: NSObject, UIGestureRecognizerDelegate {
        private weak var swipe: UIGestureRecognizer?
        private weak var before: (any UIGestureRecognizerDelegate)?
        private weak var pages: UINavigationController?

        init(of swipe: UIGestureRecognizer, in pages: UINavigationController) {
            (self.swipe, before, self.pages) = (swipe, swipe.delegate, pages)
            super.init()
            swipe.delegate = self
        }

        func close() { if swipe?.delegate === self { swipe?.delegate = before } }

        /// From the first page there is no way back, and iOS would wait for the end of a swipe that leads nowhere.
        func gestureRecognizerShouldBegin(_: UIGestureRecognizer) -> Bool { pages.map { $0.viewControllers.count > 1 && $0.transitionCoordinator == nil } ?? false }

        func gestureRecognizer(_ swipe: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
            before?.gestureRecognizer?(swipe, shouldRecognizeSimultaneouslyWith: other) ?? false
        }

        func gestureRecognizer(_ swipe: UIGestureRecognizer, shouldRequireFailureOf other: UIGestureRecognizer) -> Bool {
            before?.gestureRecognizer?(swipe, shouldRequireFailureOf: other) ?? false
        }
    }
}
