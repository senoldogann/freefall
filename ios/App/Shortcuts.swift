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
            intent: CloseLocalIntent(),
            phrases: ["\(.applicationName) 5G tünelini kapat", "\(.applicationName) tünelini kapat"],
            shortTitle: "5G tünelini kapat",
            systemImageName: "antenna.radiowaves.left.and.right.slash"
        )
    }
}
