import AppIntents

struct FreefallShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: TalkIntent(),
            phrases: ["\(.applicationName) dinle", "\(.applicationName) başlat"],
            shortTitle: "Freefall'a söyle",
            systemImageName: "arrow.down.circle"
        )
    }
}
