import AppIntents

/// Step 1 of the "Freefall 5G" Shortcut: starts the loopback packet tunnel and checks if local screen control is already ready
/// (or connects immediately if Wi-Fi is available). Returns `true` if no cellular data pause is needed, `false` if the Shortcut
/// should briefly toggle Cellular Data off, run `ConnectLocalIntent`, and immediately turn Cellular Data back on.
struct PrepareCellularIntent: AppIntent {
    static let title: LocalizedStringResource = "Freefall 5G tünelini aç"
    static let description = IntentDescription("Yerel tüneli başlatır ve hücresel veride kısa duraklama gerekip gerekmediğini söyler.")
    static let openAppWhenRun = false

    @MainActor
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        try await Alone.shared.openTunnel()
        if Alone.shared.isLocalReady {
            Assistant.shared.wake()
            return .result(value: "ready")
        }
        // On Wi-Fi (or if cellular is already paused) this succeeds immediately in ~180 ms without touching cellular data.
        if (try? await Alone.shared.connectLocal()) != nil {
            Assistant.shared.wake()
            return .result(value: "ready")
        }
        return .result(value: "pause")
    }
}

/// Step 2 of the "Freefall 5G" Shortcut: connects Freefall's local engine to the phone while Cellular Data is briefly paused
/// (~200 ms). Once open, the session stays alive after 5G returns.
struct ConnectLocalIntent: AppIntent {
    static let title: LocalizedStringResource = "Freefall'ı 5G'de bağla"
    static let description = IntentDescription("Telefonun yerel denetim bağlantısını açar. Hücresel veri açıldıktan sonra da çalışır.")
    static let openAppWhenRun = false

    @MainActor
    func perform() async throws -> some IntentResult & ReturnsValue<Bool> {
        do {
            try await Alone.shared.connectLocal()
            Assistant.shared.wake()
            return .result(value: true)
        } catch {
            // Never throw so the Shortcut ALWAYS reaches the next "Set Cellular Data = On" step!
            return .result(value: false)
        }
    }
}

/// Stops Freefall's loopback packet tunnel so another VPN (such as Tailscale) can be used again.
struct CloseLocalIntent: AppIntent {
    static let title: LocalizedStringResource = "Freefall 5G tünelini kapat"
    static let description = IntentDescription("Yerel tüneli kapatır ve diğer VPN'lere yer açar.")
    static let openAppWhenRun = false

    @MainActor
    func perform() async throws -> some IntentResult {
        try? await Alone.shared.closeTunnel()
        return .result()
    }
}
