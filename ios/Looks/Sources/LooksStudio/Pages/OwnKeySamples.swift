import Looks
import SwiftUI

/// The page "Kendi anahtarın" in every state worth a look. All amounts are made up.
@MainActor
enum OwnKeySamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            sample("own-key", state(hasKey: false)),
            sample("own-key-typed", state(hasKey: false), key: "invented"),
            sample("own-key-checking", state(hasKey: false, isBusy: true)),
            sample("own-key-working", state(hasKey: true, usedToday: 42)),
            sample("own-key-refused", state(hasKey: true, trouble: .refused, usedToday: 42)),
            sample("own-key-no-credit", state(hasKey: true, trouble: .noCredit, usedToday: 130)),
            sample("own-key-day-limit", state(hasKey: true, trouble: .dayLimit, usedToday: 250)),
            sample("own-key-offline", state(hasKey: true, trouble: .offline, usedToday: 42)),
            sample("own-key-refused-typed", state(hasKey: false, trouble: .refused)),
            sample("own-key-busy", state(hasKey: true, isBusy: true, usedToday: 42)),
        ]
    }

    private static func sample(_ name: String, _ state: OwnKeyState, key: String = "") -> PageSample {
        PageSample(name, bar: .back) { OwnKeyScreen(state: state, key: .constant(key), actions: .none) }
    }

    private static func state(hasKey: Bool, isBusy: Bool = false, trouble: OwnKeyState.Trouble? = nil, usedToday: Int = 0) -> OwnKeyState {
        OwnKeyState(hasKey: hasKey, isBusy: isBusy, trouble: trouble, usedToday: usedToday, requestLimit: 25, dayLimit: 250)
    }
}
