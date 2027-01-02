import LockedCameraCapture
import Looks
import SwiftUI

@main
struct FreefallApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var tab = ChatsTab.chats
    /// Light or dark whatever the phone is, only from a rehearsal.
    @State private var rehearsedColors: ColorScheme?
    #if DEBUG
    /// Also from a launch argument, `-page page:setup`, for the audit of the screens.
    @State private var rehearsedPage = UserDefaults.standard.string(forKey: "page") ?? ""
    #endif

    init() { Assistant.shared.wake() }

    var body: some Scene {
        WindowGroup {
            ChatsHome(assistant: .shared, tab: $tab)
                #if DEBUG
                // what lies under a rehearsed page is not to be read
                .accessibilityHidden(rehearsedPage.hasPrefix("page:"))
                .overlay {
                    switch rehearsedPage {
                    case "page:chat": RehearsedChat(plays: true)
                    case "page:chat:still": RehearsedChat(plays: false)
                    case "page:voice": NavigationStack { VoicePage(assistant: .shared) }
                    case "page:settings": SettingsView(assistant: .shared) {}
                    case "page:memory": NavigationStack { MemoryView(memory: Assistant.shared.memory, isMacThere: Assistant.shared.isMacThere) }
                    case "page:trust": NavigationStack { TrustPage(assistant: .shared) }
                    case "page:brain": NavigationStack { BrainPage(brains: Assistant.shared.brains, isMacThere: Assistant.shared.isMacThere) }
                    case let page where page.hasPrefix("page:brain:"):
                        if let provider = Provider(rawValue: page.replacing("page:brain:", with: "")) { NavigationStack { ProviderPage(provider: provider, brains: Assistant.shared.brains) }.id(provider) }
                    case "page:setup": NavigationStack { SetupPage(ownWay: Assistant.shared.ownWay, mind: Assistant.shared.mind) }
                    case "page:pairing": NavigationStack { PairingPage(ownWay: Assistant.shared.ownWay) }
                    case "page:ownKey": NavigationStack { OwnKeyPage(mind: Assistant.shared.mind) }
                    case "page:vault": NavigationStack { VaultPage(assistant: .shared) }
                    case "page:look": NavigationStack { AppearanceView() }
                    case "page:buttons": NavigationStack { ButtonsPage() }
                    default: EmptyView()
                    }
                }
                #endif
                .modifier(Dressed())
                .modifier(InStep(scheme: rehearsedColors))
                .task {
                    #if DEBUG
                    Assistant.shared.onRehearsal = open
                    if rehearsedPage == "question" { Assistant.shared.rehearseInquiry() }
                    if rehearsedPage == "many" { RehearsedChat.fill(Assistant.shared.chats) }
                    if rehearsedPage == "frames" { RehearsedChat.watchFrames() }
                    #endif
                    await Assistant.shared.prepare()
                }
                .task(id: scenePhase) { if scenePhase == .active { await Assistant.shared.keepCalling() } }
                .onOpenURL(perform: open)
                // Camera Control on a locked phone, after Face ID
                .onContinueUserActivity(NSUserActivityTypeLockedCameraCapture) { _ in
                    Task { try? await Assistant.shared.visitor.press(on: "Camera Control on the lock screen") }
                }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Assistant.shared.cameToFront() }
            if phase == .active { Assistant.shared.vault.appCame() }
            if phase == .background { Assistant.shared.vault.appLeft() }
        }
    }

    private func open(_ link: URL) {
        switch link.host() {
        case "memory": tab = .memory
        case "pair":
            if let key = field("key", of: link).flatMap(Key.init(hex:)) { Assistant.shared.meet(key) }
        case "mac":
            if let address = field("address", of: link), let proof = field("proof", of: link) { Assistant.shared.call(macAt: address, proof: proof) }
        #if DEBUG
        case "rehearse":
            guard let key = field("key", of: link).flatMap(Key.init(hex:)), let words = field("words", of: link) else { return }
            guard Key.read().key == key else { return }
            if let mode = TrustMode(rawValue: words.replacing("mode:", with: "")) { Assistant.shared.trust = Assistant.shared.trust.with(mode, until: nil); return }
            if words == "diary" { Assistant.shared.tellDiary(); return }
            if words == "probe" { Assistant.shared.tellProbe(); return }
            if words == "invite" { Task { try? await Assistant.shared.ownWay.invite() }; return }
            // try:<provider>:<model>, use:<provider>:<model>, key:<provider>:<an invented key>
            let parts = words.split(separator: ":", maxSplits: 2).map(String.init)
            if parts.count == 3, let provider = Provider(rawValue: parts[1]) {
                if parts[0] == "try" { return Assistant.shared.brains.examine(parts[2], of: provider) }
                if parts[0] == "use" { return Assistant.shared.brains.use(parts[2], of: provider) }
                if parts[0] == "key" { return Assistant.shared.brains.keep(parts[2], for: provider) }
            }
            // the same, and a voice says something then
            if words.hasPrefix("button:") {
                let sentence = words.replacing("button:", with: "")
                Task {
                    await Assistant.shared.rehearseNext(sentence, for: key)
                    try? await Assistant.shared.visitor.press(on: "a rehearsed button")
                }
                return
            }
            // as if Camera Control had opened the app
            if words == "button" { Task { try? await Assistant.shared.visitor.press(on: "a rehearsed button") }; return }
            if words.hasPrefix("page:") { rehearsedPage = words; return }
            for (word, key) in [("look:", Taste.lookKey), ("family:", Taste.familyKey), ("size:", Taste.sizeKey)] where words.hasPrefix(word) {
                // nothing after the colon is the choice of the look, or of iOS
                let choice = words.dropFirst(word.count)
                return UserDefaults.standard.set(choice.isEmpty ? nil : String(choice), forKey: key)
            }
            if words.hasPrefix("chats:"), let size = Double(words.dropFirst("chats:".count)) { return UserDefaults.standard.set(size, forKey: ChatTextSize.key) }
            if ["silent", "aloud"].contains(words) { Loudspeaker.isSilent = words == "silent"; return }
            if let voice = Voice.allCases.first(where: { "voice:\($0)" == words }) { UserDefaults.standard.set(voice.rawValue, forKey: Voice.key); return }
            // said in a chat of its own, also while something else is under way
            if words.hasPrefix("new:") { return Assistant.shared.rehearseSaid(String(words.dropFirst("new:".count)), to: UUID()) }
            if words.hasPrefix("say:") { return Assistant.shared.rehearseHearing(words.replacing("say:", with: "")) }
            if words.hasPrefix("talk:") { return Assistant.shared.rehearseTalk(words.replacing("talk:", with: "").split(separator: "|").map(String.init)) }
            if words.hasPrefix("state:") { return Assistant.shared.rehearseState(words.replacing("state:", with: "")) }
            if words == "words" { return Assistant.shared.rehearseWords() }
            if words.hasPrefix("here:") { return Assistant.shared.rehearseHere(String(words.dropFirst("here:".count))) }
            // stands in for his finger on the card, for steps of a test that have to be asked for
            if ["yes", "no"].contains(words) { return Assistant.shared.answer(words == "yes") }
            if ["light", "dark"].contains(words) { rehearsedColors = words == "light" ? .light : .dark; return }
            if words == "question" { Assistant.shared.rehearseInquiry() } else { Assistant.shared.rehearse(words) }
        #endif
        default: break
        }
    }

    private func field(_ name: String, of link: URL) -> String? {
        URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == name }?.value
    }
}
