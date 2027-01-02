import Looks
import Reflex
import SwiftUI

/// All of the app: the chats, and beside them what is planned, what is remembered and the settings, with one bar below them.
struct ChatsHome: View {
    let assistant: Assistant
    @Binding var tab: ChatsTab
    /// The chat that lies over the list. One that has just been begun has nothing in it yet.
    @State private var path: [ChatSummary.ID] = []
    /// Those that he has marked in the list. Nil while he marks none.
    @State private var chosen: Set<ChatSummary.ID>?
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        TabView(selection: $tab) {
            Tab(value: ChatsTab.chats) {
                NavigationStack(path: $path) {
                    ChatsPage(assistant: assistant, chosen: $chosen) { path = [$0] }
                        .toolbarVisibility(.hidden, for: .navigationBar)
                        .navigationDestination(for: ChatSummary.ID.self) { chat in
                            ChatPage(assistant: assistant, chat: chat) { path = [] }.id(chat)
                        }
                }
                .toolbarVisibility(.hidden, for: .tabBar)
            }
            Tab(value: ChatsTab.plans) { PlansHome(assistant: assistant) { show(assistant.talkedIn) }.toolbarVisibility(.hidden, for: .tabBar) }
            Tab(value: ChatsTab.memory) { NavigationStack { MemoryView(memory: assistant.memory, isMacThere: assistant.isMacThere) }.toolbarVisibility(.hidden, for: .tabBar) }
            Tab(value: ChatsTab.settings) { SettingsView(assistant: assistant) { show(assistant.talkedIn) }.toolbarVisibility(.hidden, for: .tabBar) }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            // while he marks chats the list has a bar of its own there
            if tab != .chats || path.isEmpty && chosen == nil {
                ChatsBar(selected: tab, attention: assistant.chats.isAsking ? .waiting : .none, select: { tab = $0 }, newChat: { show(UUID()) })
            }
        }
        // two fingers twice, with VoiceOver
        .accessibilityAction(.magicTap, magicTap)
        .overlay {
            if let request = assistant.vaultRequest {
                VaultApprovalScreen(request: request, trouble: assistant.vaultTrouble, answer: assistant.answer).accessibilityAddTraits(.isModal)
            }
        }
        .alert(localized("Yeni bir Mac"), isPresented: .constant(assistant.newcomer != nil)) {
            Button(localized("İzin ver")) { assistant.decide(onNewcomer: true) }
            Button(localized("Reddet"), role: .cancel) { assistant.decide(onNewcomer: false) }
        } message: {
            Text(localized("Bir Mac bu iPhone'u yönetmek istiyor. Bunu sen başlatmadıysan reddet."))
        }
        .sensoryFeedback(trigger: assistant.phase) { _, phase in
            switch phase {
            case .listening: .start
            case .landed: .success
            case .failed: .error
            case .asking: .warning
            case .idle, .working: nil
            }
        }
        // he called from another app, or is asked something: then he wants to see that chat, unless he has one before him
        .onChange(of: assistant.phase, initial: true) { _, phase in
            if phase == .listening || phase == .asking, path.isEmpty { show(assistant.talkedIn) }
        }
        // the island has just shown him something of a chat, and that is what he comes for
        .onChange(of: scenePhase) { _, scene in
            if scene == .active, [.asking, .landed, .failed].contains(assistant.phase), path.last != assistant.talkedIn { show(assistant.talkedIn) }
        }
    }

    private func show(_ chat: ChatSummary.ID) { (tab, path) = (.chats, [chat]) }

    /// Begins to listen or stops. It never answers a question: that would be a yes or no nobody has chosen.
    private func magicTap() {
        switch assistant.phase {
        case .asking: break
        case .working: assistant.stop()
        case .listening: Task { await assistant.endSentence() }
        case .idle, .landed, .failed: Task { try? await assistant.listen() }
        }
    }
}

/// The list of all chats.
private struct ChatsPage: View {
    let assistant: Assistant
    @Binding var chosen: Set<ChatSummary.ID>?
    let open: (ChatSummary.ID) -> Void
    @State private var search: String?
    @State private var isOlderOpen = false
    @State private var editing: Editing?
    @State private var renamed: ChatRow?
    @State private var name = ""
    @State private var doomed: ChatRow?
    /// What iOS has not asked for yet.
    @State private var missing: [Permission] = []
    @AppStorage("putAway") private var putAway = PutAway(since: [:])
    @Environment(\.scenePhase) private var scenePhase

    /// A group that is changed, or a new one and the chat that goes into it at once.
    private struct Editing: Identifiable {
        let id = UUID()
        let group: ChatGroup?
        let chat: ChatSummary.ID?
    }

    var body: some View {
        // days, and the end of full trust, go by the clock
        TimelineView(.everyMinute) { timeline in
            ChatListScreen(state: state(at: timeline.date), actions: actions)
        }
        .sheet(item: $editing) { editing in
            GroupSheet(draft: editing.group.map(GroupDraft.init(group:)) ?? GroupDraft(name: "", glyph: .folder, tint: .blue), mode: editing.group == nil ? .create : .edit, actions: saving(editing)).modifier(Dressed())
        }
        .modifier(Renaming(isShown: $renamed, name: $name) { assistant.chats.rename($0.id, $1) })
        .modifier(Deleting(doomed: $doomed) { assistant.remove($0.id) })
        .onChange(of: scenePhase, initial: true) { findMissing() }
    }

    private func choose(_ choosing: ChoosingChats, among state: ChatListState) {
        switch choosing {
        case let .begin(chat): withAnimation { chosen = Set([chat].compactMap(\.self)) }
        case let .toggle(chat): chosen?.formSymmetricDifference([chat])
        case .all: chosen?.formUnion(state.choosable)
        case .none: chosen = []
        case .end: withAnimation { chosen = nil }
        case .delete:
            withAnimation {
                chosen?.forEach(assistant.remove)
                chosen = nil
            }
        }
    }

    private func state(at now: Date) -> ChatListState {
        ChatListState(
            rows: assistant.chats.rows, groups: assistant.chats.groups, notices: assistant.notices(at: now).filter { !putAway.hides($0, at: now) },
            needsPermission: !missing.isEmpty, search: search, isOlderOpen: isOlderOpen, chosen: chosen, now: now
        )
    }

    private func findMissing() { missing = Permission.allCases.filter(\.canBeAsked) }

    private func allow() async {
        for permission in missing { await assistant.hands.ask(for: permission) }
        findMissing()
    }

    private var actions: ChatListActions {
        ChatListActions(
            open: { open($0.id) },
            delete: { doomed = $0 },
            choose: { choose($0, among: state(at: .now)) },
            renameChat: { (name, renamed) = ($0.title, $0) },
            moveChat: { assistant.chats.move($0.id, to: $1) },
            toggleGroup: { assistant.chats.fold($0) },
            renameGroup: { editing = Editing(group: $0, chat: nil) },
            editGroup: { editing = Editing(group: $0, chat: nil) },
            ungroup: { assistant.chats.takeApart($0.id) },
            newGroup: { editing = Editing(group: nil, chat: $0?.id) },
            toggleOlder: { isOlderOpen.toggle() },
            search: { search = $0 },
            ask: { words in
                let chat = UUID()
                open(chat)
                assistant.write(words, with: nil, in: chat)
            },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            putAway: { putAway = putAway.with($0, at: .now, shown: assistant.notices(at: .now)) },
            allow: { Task { await allow() } }
        )
    }

    private func saving(_ editing: Editing) -> GroupSheetActions {
        GroupSheetActions(
            save: { draft in
                let group = ChatGroup(id: editing.group?.id ?? UUID(), name: draft.trimmedName, glyph: draft.glyph, tint: draft.tint, isOpen: editing.group?.isOpen ?? true)
                assistant.chats.put(group)
                if let chat = editing.chat { assistant.chats.move(chat, to: group.id) }
                self.editing = nil
            },
            cancel: { self.editing = nil },
            ungroup: editing.group.map { group in
                {
                    assistant.chats.takeApart(group.id)
                    self.editing = nil
                }
            }
        )
    }
}

/// Asks for another name of a chat.
struct Renaming: ViewModifier {
    @Binding var isShown: ChatRow?
    @Binding var name: String
    let rename: (ChatRow, String) -> Void

    func body(content: Content) -> some View {
        content.alert(localized("Sohbetin adı"), isPresented: Binding { isShown != nil } set: { if !$0 { isShown = nil } }, presenting: isShown) { row in
            TextField(localized("Ad"), text: $name)
            Button(localized("Kaydet")) { rename(row, name) }
            Button(localized("Vazgeç"), role: .cancel) {}
        }
    }
}

/// What is deleted is gone from the phone, so he is asked.
struct Deleting: ViewModifier {
    @Binding var doomed: ChatRow?
    let delete: (ChatRow) -> Void

    func body(content: Content) -> some View {
        content.confirmationDialog(localized("Sohbet silinsin mi?"), isPresented: Binding { doomed != nil } set: { if !$0 { doomed = nil } }, titleVisibility: .visible, presenting: doomed) { row in
            Button(localized("Sil"), role: .destructive) { withAnimation { delete(row) } }
        } message: { row in
            Text(row.standing.isUnderWay ? localized("Süren iş de durur. Yazılanlar ve resimler telefondan silinir.") : localized("Yazılanlar ve resimler telefondan silinir."))
        }
    }
}
