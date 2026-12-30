import AppIntents

struct FreefallShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: TalkIntent(),
            phrases: ["\(.applicationName) dinle", "\(.applicationName) başlat"],
            shortTitle: "Freefall'a söyle",
            systemImageName: "arrow.down.circle"
        )
        AppShortcut(
            intent: CallIntent(),
            phrases: ["\(.applicationName) seslen", "\(.applicationName) beni duy"],
            shortTitle: "Freefall'a seslen",
            systemImageName: "waveform.circle"
        )
        AppShortcut(
            intent: TellIntent(),
            phrases: ["\(.applicationName)'a söyle"],
            shortTitle: "Freefall'a iş ver",
            systemImageName: "text.bubble"
        )
    }
}
