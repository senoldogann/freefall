import Looks
import SwiftUI

/// Hands the conversation to the look that is worn, and what the owner does on the screen back to the assistant.
struct HomeView: View {
    /// What lies over the first page. iOS shows only one at a time, and "benim hakkımda ne biliyorsun" may be said anywhere.
    enum Sheet: Identifiable {
        case settings, memory, history

        var id: Self { self }
    }

    let assistant: Assistant
    @Binding var sheet: Sheet?
    /// What iOS has not asked for yet.
    @State private var missing: [Permission] = []
    @State private var draft = Draft()
    @State private var problem: String?
    @AppStorage("putAway") private var putAway = PutAway(since: [:])
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        // full trust ends by the clock
        TimelineView(.everyMinute) { timeline in
            HomeScreen(state: state(at: timeline.date), markdown: assistant.markdown, level: { Double(assistant.level) }, actions: actions)
        }
        // two fingers twice, with VoiceOver
        .accessibilityAction(.magicTap, magicTap)
        .modifier(AttachmentPickers(draft: draft))
        .overlay {
            if let request = assistant.vaultRequest {
                VaultApprovalScreen(request: request, trouble: assistant.vaultTrouble, answer: assistant.answer).accessibilityAddTraits(.isModal)
            }
        }
        // or it would lie over the question
        .onChange(of: assistant.vaultRequest) { if $1 != nil { sheet = nil } }
        .sheet(item: $sheet) { sheet in
            Group {
                switch sheet {
                case .settings: SettingsView(assistant: assistant)
                case .history: PageSheet { close in PastPage(assistant: assistant, close: close) }
                case .memory: PageSheet { _ in MemoryView(memory: assistant.memory, isMacThere: assistant.isMacThere) }
                }
            }
            .modifier(Dressed())
        }
        .alert(localized("Yeni bir Mac"), isPresented: .constant(assistant.newcomer != nil)) {
            Button(localized("İzin ver")) { assistant.decide(onNewcomer: true) }
            Button(localized("Reddet"), role: .cancel) { assistant.decide(onNewcomer: false) }
        } message: {
            Text(localized("Bir Mac bu iPhone'u yönetmek istiyor. Bunu sen başlatmadıysan reddet."))
        }
        .alert("Dinleyemiyorum", isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button(localized("Tamam")) { problem = nil }
        } message: { Text($0) }
        .sensoryFeedback(trigger: assistant.phase) { _, phase in
            switch phase {
            case .listening: .start
            case .landed: .success
            case .failed: .error
            case .asking: .warning
            case .idle, .working: nil
            }
        }
        .onChange(of: scenePhase, initial: true) { findMissing() }
    }

    private func state(at date: Date) -> HomeState {
        var state = HomeState(
            flight: Flight(phase: assistant.phase, altitude: assistant.altitude, heard: assistant.heard, status: assistant.status, inquiry: assistant.inquiry),
            notices: notices(at: date).filter { !putAway.hides($0, at: date) },
            needsPermission: !missing.isEmpty,
            hasPast: !assistant.past.isEmpty
        )
        // what is added only the agent in this app can read, and that one has no hands without the tunnel
        state.tray = Build.hasTunnel ? draft.tray : nil
        state.steps = assistant.shownJob?.steps ?? []
        state.isReading = assistant.isReading
        state.hasPlaces = assistant.hasPlaces
        state.isListeningOn = assistant.isListeningOn
        return state
    }

    private func notices(at date: Date) -> [Notice] {
        var notices: [Notice] = []
        if !assistant.phase.isBusy {
            if assistant.alone.isOn {
                // no Mac is missed, but its own hands may be
                if !assistant.ownWay.isReady { notices.append(.warning(localized("Ekrana ulaşamıyorum. Ayarlar'da “Dışarıda”, sonra “Mac olmadan kur” sayfasına bak."))) }
            } else if !assistant.isMacThere { notices.append(.noMac) } else if !assistant.isScreenInReach { notices.append(.afar) }
            notices += assistant.notices.map(Notice.warning)
        }
        let trust = assistant.trust.current(at: date)
        if trust.mode == .full { notices.append(.fullTrust(end: trust.end)) }
        return notices
    }

    private var actions: HomeActions {
        HomeActions(
            talk: { Task { await talk() } },
            beginWriting: assistant.beginWriting,
            stop: assistant.stop,
            answer: assistant.answer,
            ask: assistant.ask,
            submit: { assistant.ask($0, with: draft.take()) },
            attach: draft.act,
            allow: { Task { await allow() } },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            putAway: { putAway = putAway.with($0, at: .now, shown: notices(at: .now)) },
            openSettings: { sheet = .settings },
            openHistory: { sheet = .history },
            copy: Clipboard.lend,
            readAloud: assistant.readAloud,
            hush: assistant.hush,
            showOnMap: assistant.showOnMap
        )
    }

    private func talk() async {
        // here his finger says that he is done, and never that he calls
        if assistant.phase == .listening { return await assistant.endSentence() }
        do { try await assistant.listen() } catch { problem = Assistant.reason(for: error) }
    }

    /// Begins to listen or stops. It never answers a question: that would be a yes or no nobody has chosen.
    private func magicTap() {
        switch assistant.phase {
        case .asking: break
        case .working: assistant.stop()
        case .idle, .listening, .landed, .failed: Task { await talk() }
        }
    }

    private func findMissing() { missing = Permission.allCases.filter(\.canBeAsked) }

    private func allow() async {
        for permission in missing { await assistant.hands.ask(for: permission) }
        findMissing()
    }
}
