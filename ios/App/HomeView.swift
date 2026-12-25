import Looks
import SwiftUI

/// Hands the conversation to the look that is worn, and what the owner does on the screen back to the assistant.
struct HomeView: View {
    /// What lies over the first page. iOS shows only one at a time, and "benim hakkımda ne biliyorsun" may be said anywhere.
    enum Sheet: Identifiable {
        case settings, memory

        var id: Self { self }
    }

    let assistant: Assistant
    @Binding var sheet: Sheet?
    /// What iOS has not asked for yet.
    @State private var missing: [Permission] = []
    @State private var problem: String?
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        // full trust ends by the clock
        TimelineView(.everyMinute) { timeline in
            HomeScreen(state: state(at: timeline.date), level: { Double(assistant.level) }, actions: actions)
        }
        .sheet(item: $sheet) { sheet in
            Group {
                switch sheet {
                case .settings: SettingsView(assistant: assistant)
                case .memory: MemorySheet(memory: assistant.memory, isMacThere: assistant.isMacThere)
                }
            }
            .modifier(Dressed())
        }
        .alert("Yeni bir Mac", isPresented: .constant(assistant.newcomer != nil)) {
            Button("İzin ver") { assistant.decide(onNewcomer: true) }
            Button("Reddet", role: .cancel) { assistant.decide(onNewcomer: false) }
        } message: {
            Text("Başka bir Mac bu iPhone'u yönetmek istiyor. Bunu sen başlatmadıysan reddet.")
        }
        .alert("Dinleyemiyorum", isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button("Tamam") { problem = nil }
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
            notices: notices(at: date),
            needsPermission: !missing.isEmpty,
            past: assistant.past.prefix(8).map { PastRequest(id: $0.id, request: $0.request, result: $0.answer ?? $0.result, hasWorked: $0.hasWorked) }
        )
        state.steps = assistant.shownJob?.steps ?? []
        return state
    }

    private func notices(at date: Date) -> [Notice] {
        var notices: [Notice] = []
        if !assistant.phase.isBusy {
            if !assistant.isMacThere { notices.append(.noMac) }
            notices += assistant.notices.map(Notice.warning)
        }
        let trust = assistant.trust.current(at: date)
        if trust.mode == .full { notices.append(.fullTrust(end: trust.end)) }
        return notices
    }

    private var actions: HomeActions {
        HomeActions(
            talk: { Task { await talk() } },
            stop: assistant.stop,
            answer: assistant.answer,
            ask: assistant.ask,
            allow: { Task { await allow() } },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            openSettings: { sheet = .settings }
        )
    }

    private func talk() async {
        do {
            try await assistant.listen()
        } catch Ear.Failure.notAllowed {
            problem = "Mikrofona izin vermen gerekiyor: Ayarlar, Uygulamalar, Freefall, Mikrofon."
        } catch Ear.Failure.noTurkish {
            problem = "Bu iPhone'da Türkçe dikte bulunamadı."
        } catch {
            problem = "Mikrofon şu an başka bir uygulamada olabilir."
        }
    }

    private func findMissing() { missing = Permission.allCases.filter(\.canBeAsked) }

    private func allow() async {
        for permission in missing { await assistant.hands.ask(for: permission) }
        findMissing()
    }
}

#Preview { HomeView(assistant: .shared, sheet: .constant(nil)) }
