import Looks
import SwiftUI

/// The page "Düğmelerle başlat" in every state worth a look.
@MainActor
enum ButtonsSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("buttons", bar: .back) { page(ButtonsState(placed: 2, camera: .given, opensWhenLocked: false), nil) },
            PageSample("buttons-first", bar: .back) { page(ButtonsState(placed: 0, camera: .open, opensWhenLocked: false), .action) },
            // the longest steps
            PageSample("buttons-lock", bar: .back) { page(ButtonsState(placed: nil, camera: .given, opensWhenLocked: true), .lockScreen) },
            PageSample("buttons-camera", bar: .back) { page(ButtonsState(placed: 1, camera: .refused, opensWhenLocked: false), .camera) },
        ]
    }

    private static func page(_ state: ButtonsState, _ opened: PhoneButton?) -> ButtonsScreen { ButtonsScreen(state: state, opened: opened, actions: .none) }
}
