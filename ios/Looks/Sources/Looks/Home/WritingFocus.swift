import Foundation

/// Asks the writing field of the control bar to take the keyboard. Icon-first looks press it from their keyboard sign.
@MainActor
@Observable
final class WritingFocus {
    var pulse = 0

    func request() { pulse += 1 }
}
