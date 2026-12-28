import LockedCameraCapture
import Looks
import SwiftUI

@main
struct FreefallApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var sheet: HomeView.Sheet?
    /// Light or dark whatever the phone is, only from a rehearsal.
    @State private var rehearsedColors: ColorScheme?
    #if DEBUG
    @State private var rehearsedPage = ""
    #endif

    init() { Assistant.shared.wake() }

    var body: some Scene {
        WindowGroup {
            HomeView(assistant: .shared, sheet: $sheet)
                #if DEBUG
                .overlay {
                    switch rehearsedPage {
                    case "page:voice": NavigationStack { VoicePage(assistant: .shared) }
                    case "page:settings": SettingsView(assistant: .shared)
                    case "page:memory": NavigationStack { MemoryView(memory: Assistant.shared.memory, isMacThere: Assistant.shared.isMacThere) }
                    case "page:history": PastSheet(assistant: .shared)
                    case "page:trust": NavigationStack { TrustPage(assistant: .shared) }
                    case "page:brain": NavigationStack { BrainPage(brains: Assistant.shared.brains, isMacThere: Assistant.shared.isMacThere) }
                    case let page where page.hasPrefix("page:brain:"):
                        if let provider = Provider(rawValue: page.replacing("page:brain:", with: "")) { NavigationStack { ProviderPage(provider: provider, brains: Assistant.shared.brains) }.id(provider) }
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
        }
    }

    private func open(_ link: URL) {
        switch link.host() {
        case "talk": Task { try? await Assistant.shared.listen() }
        case "memory": sheet = .memory
        case "pair":
            if let key = field("key", of: link).flatMap(Key.init(hex:)) { Assistant.shared.meet(key) }
        case "mac":
            if let address = field("address", of: link), let proof = field("proof", of: link) { Assistant.shared.call(macAt: address, proof: proof) }
        #if DEBUG
        case "rehearse":
            guard let key = field("key", of: link).flatMap(Key.init(hex:)), let words = field("words", of: link) else { return }
            guard Key.read().key == key else { return }
            if let mode = Trust.Mode(rawValue: words.replacing("mode:", with: "")) { Assistant.shared.trust = Assistant.shared.trust.with(mode, until: nil); return }
            if words == "diary" { Assistant.shared.tellDiary(); return }
            if words == "invite" { Task { try? await Assistant.shared.ownWay.invite() }; return }
            if words == "lose" { Assistant.shared.losesNextAnswer = true; return }
            // try:<provider>:<model>, use:<provider>:<model>, key:<provider>:<an invented key>
            let parts = words.split(separator: ":", maxSplits: 2).map(String.init)
            if parts.count == 3, let provider = Provider(rawValue: parts[1]) {
                if parts[0] == "try" { return Assistant.shared.brains.examine(parts[2], of: provider) }
                if parts[0] == "use" { return Assistant.shared.brains.use(parts[2], of: provider) }
                if parts[0] == "key" { return Assistant.shared.brains.keep(parts[2], for: provider) }
            }
            // as if Camera Control had opened the app
            // the same, and a voice says something then
            if words.hasPrefix("button:") {
                let sentence = words.replacing("button:", with: "")
                Task {
                    await Assistant.shared.rehearseNext(sentence, for: key)
                    try? await Assistant.shared.visitor.press(on: "a rehearsed button")
                }
                return
            }
            if words == "button" { Task { try? await Assistant.shared.visitor.press(on: "a rehearsed button") }; return }
            if words.hasPrefix("page:") { rehearsedPage = words; return }
            for (word, key) in [("look:", Taste.lookKey), ("family:", Taste.familyKey), ("size:", Taste.sizeKey)] where words.hasPrefix(word) {
                // nothing after the colon is the choice of the look, or of iOS
                let choice = words.dropFirst(word.count)
                return UserDefaults.standard.set(choice.isEmpty ? nil : String(choice), forKey: key)
            }
            if ["silent", "aloud"].contains(words) { Loudspeaker.isSilent = words == "silent"; return }
            if let voice = Voice.allCases.first(where: { "voice:\($0)" == words }) { UserDefaults.standard.set(voice.rawValue, forKey: Voice.key); return }
            if words.hasPrefix("say:") { return Assistant.shared.rehearseHearing(words.replacing("say:", with: ""), for: key) }
            if words.hasPrefix("state:") { return Assistant.shared.rehearseState(words.replacing("state:", with: ""), for: key) }
            // stands in for his finger on the card, for steps of a test that have to be asked for
            if ["yes", "no"].contains(words) { return Assistant.shared.answer(words == "yes") }
            if words == "languages" { return Assistant.shared.tellLanguages() }
            if words == "result" { return Assistant.shared.rehearseResult(for: key) }
            if ["light", "dark"].contains(words) { rehearsedColors = words == "light" ? .light : .dark; return }
            if words == "question" { Assistant.shared.rehearseInquiry(for: key) } else { Assistant.shared.rehearse(words, for: key) }
        #endif
        default: break
        }
    }

    private func field(_ name: String, of link: URL) -> String? {
        URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == name }?.value
    }
}
