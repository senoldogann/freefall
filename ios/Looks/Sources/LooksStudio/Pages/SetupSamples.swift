import Looks
import SwiftUI

/// The page "Mac olmadan kur" in every state worth a look.
@MainActor
enum SetupSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            sample("setup-start", SetupState(tunnel: .off, pairing: .notYet, image: .notYet, ownKey: missingKey)),
            sample("setup-tunnel-starting", SetupState(tunnel: .starting, pairing: .notYet, image: .notYet, ownKey: missingKey)),
            sample("setup-tunnel-failed", SetupState(tunnel: .failed("iOS bağlantı iznini vermedi. Yeniden açıp “İzin Ver”i seç."), pairing: .notYet, image: .notYet, ownKey: missingKey)),
            sample("setup-airplane", SetupState(tunnel: .shutOut, pairing: .done, image: .ready, ownKey: workingKey)),
            sample("setup-pair", SetupState(tunnel: .on, pairing: .notYet, image: .notYet, ownKey: missingKey)),
            sample("setup-pair-waiting", SetupState(tunnel: .on, pairing: .waiting(name: "Freefall 4821"), image: .notYet, ownKey: missingKey)),
            sample("setup-pair-no-wifi", SetupState(tunnel: .on, pairing: .failed(.noWiFi), image: .notYet, ownKey: missingKey)),
            sample("setup-pair-ended", SetupState(tunnel: .on, pairing: .ended, image: .ready, ownKey: workingKey)),
            sample("setup-image", SetupState(tunnel: .on, pairing: .done, image: .notYet, ownKey: missingKey)),
            sample("setup-image-loading", SetupState(tunnel: .on, pairing: .done, image: .loading, ownKey: missingKey)),
            sample("setup-image-wifi", SetupState(tunnel: .on, pairing: .done, image: .needsWiFi, ownKey: workingKey)),
            sample("setup-image-unlock", SetupState(tunnel: .on, pairing: .done, image: .needsUnlock, ownKey: missingKey)),
            sample("setup-image-failed", SetupState(tunnel: .on, pairing: .done, image: .failed("Apple sunucusuna ulaşılamadı."), ownKey: missingKey)),
            sample("setup-key", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: missingKey)),
            sample("setup-key-busy", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: busyKey)),
            sample("setup-key-model", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: noModelKey)),
            sample("setup-key-no-credit", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: noCreditKey)),
            sample("setup-key-offline", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: offlineKey)),
            sample("setup-ready", SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: workingKey)),
        ]
    }

    private static let claude = KeyHouse(id: "claude_key", name: "Claude", company: "Anthropic", toCompany: "Anthropic'e", console: "Claude Console", isClaude: true)
    private static let sonnet = BrainModel(id: "claude-sonnet-5-6", name: "Sonnet 5.6")

    private static let missingKey = OwnKeyState(houses: [claude], house: claude, model: nil, efforts: [], effort: nil, hasKey: false, isBusy: false, trouble: nil, usedToday: 0, requestLimit: 50, dayLimit: 500)
    private static let busyKey = OwnKeyState(houses: [claude], house: claude, model: sonnet, efforts: [], effort: nil, hasKey: false, isBusy: true, trouble: nil, usedToday: 0, requestLimit: 50, dayLimit: 500)
    private static let noModelKey = OwnKeyState(houses: [claude], house: claude, model: nil, efforts: [], effort: nil, hasKey: true, isBusy: false, trouble: nil, usedToday: 0, requestLimit: 50, dayLimit: 500)
    private static let noCreditKey = OwnKeyState(houses: [claude], house: claude, model: sonnet, efforts: [], effort: nil, hasKey: true, isBusy: false, trouble: .noCredit, usedToday: 130, requestLimit: 50, dayLimit: 500)
    private static let offlineKey = OwnKeyState(houses: [claude], house: claude, model: sonnet, efforts: [], effort: nil, hasKey: true, isBusy: false, trouble: .offline, usedToday: 42, requestLimit: 50, dayLimit: 500)
    private static let workingKey = OwnKeyState(houses: [claude], house: claude, model: sonnet, efforts: [], effort: nil, hasKey: true, isBusy: false, trouble: nil, usedToday: 42, requestLimit: 50, dayLimit: 500)

    private static func sample(_ name: String, _ state: SetupState) -> PageSample {
        PageSample(name, bar: .back) { SetupScreen(state: state, actions: .none) }
    }
}
