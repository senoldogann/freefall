import UIKit
import UniformTypeIdentifiers

/// The clipboard of the phone.
enum Clipboard {
    private static let minutes = 10

    /// For an answer. It may be somebody's message or a code, so it does not go to the owner's other devices, and is gone after a while.
    @MainActor
    static func lend(_ text: String) {
        UIPasteboard.general.setItems([[UTType.utf8PlainText.identifier: text]], options: [.localOnly: true, .expirationDate: Date.now.addingTimeInterval(Double(minutes) * 60)])
    }
}
