import Looks
import SwiftUI

/// Fills the page of one chat with what stands in it, and takes what he does there to the assistant.
struct ChatPage: View {
    private enum Sheet: Identifiable {
        case brain, vault, newGroup

        var id: Self { self }
    }

    let assistant: Assistant
    let chat: ChatSummary.ID
    let back: () -> Void
    @State private var book: ChatBook
    @State private var words: String
    @State private var draft = Draft()
    @State private var sheet: Sheet?
    @State private var drawn: DrawnSteps?
    @State private var renamed: ChatRow?
    @State private var name = ""
    @State private var doomed: ChatRow?
    @State private var isMoving = false
    @State private var problem: String?

    /// The request whose steps are looked at.
    private struct DrawnSteps: Identifiable { let id: UUID }

    init(assistant: Assistant, chat: ChatSummary.ID, back: @escaping () -> Void) {
        self.assistant = assistant
        self.chat = chat
        self.back = back
        _book = State(initialValue: assistant.chats.book(of: chat))
        _words = State(initialValue: assistant.chats.unsent[chat] ?? "")
    }

    private var row: ChatRow? { assistant.chats.row(of: chat) }

    var body: some View {
        // full trust ends by the clock
        TimelineView(.everyMinute) { timeline in
            ChatScreen(
                state: state, live: book.live, last: last, composer: composer(at: timeline.date), draft: $words, flight: assistant.flight(in: chat), level: { Double(assistant.level) }, actions: actions
            )
        }
        .toolbarVisibility(.hidden, for: .navigationBar)
        .background { SwipeBack() }
        .modifier(AttachmentPickers(draft: draft))
        .onAppear {
            assistant.chatInSight = chat
            assistant.chats.look(at: chat)
        }
        .onDisappear {
            assistant.chats.unsent[chat] = words.isEmpty ? nil : words
            guard assistant.chatInSight == chat else { return }
            assistant.chatInSight = nil
            assistant.chats.look(at: nil)
        }
        .sheet(item: $sheet) { sheet in
            Group {
                switch sheet {
                case .brain: BrainChooser(assistant: assistant)
                case .vault: PageSheet { _ in VaultPage(assistant: assistant) }
                case .newGroup:
                    GroupSheet(draft: GroupDraft(name: "", glyph: .folder, tint: .blue), mode: .create, actions: GroupSheetActions(save: { draft in
                        let group = ChatGroup(name: draft.trimmedName, glyph: draft.glyph, tint: draft.tint)
                        assistant.chats.put(group)
                        move(to: group.id)
                    }, cancel: { self.sheet = nil }, ungroup: nil))
                }
            }
            .modifier(Dressed())
        }
        .confirmationDialog(localized("Hangi gruba?"), isPresented: $isMoving, titleVisibility: .visible) {
            ForEach(assistant.chats.groups) { group in Button(group.name) { move(to: group.id) } }
            if row?.group != nil { Button(localized("Gruptan çıkar")) { move(to: nil) } }
            Button(localized("Yeni grup")) { sheet = .newGroup }
        }
        .fullScreenCover(item: $drawn) { steps in StepsPage(assistant: assistant, turn: steps.id) { drawn = nil } }
        .modifier(Renaming(isShown: $renamed, name: $name) { assistant.chats.rename($0.id, $1) })
        .modifier(Deleting(doomed: $doomed) { row in
            back()
            assistant.remove(row.id)
        })
        .alert(localized("Dinleyemiyorum"), isPresented: .constant(problem != nil), presenting: problem) { _ in
            Button(localized("Tamam")) { problem = nil }
        } message: { Text($0) }
        // whoever writes does not want to be heard
        .onChange(of: words.isEmpty) { _, isEmpty in if !isEmpty { assistant.beginWriting() } }
        #if DEBUG
        .background { FrameCount(live: book.live) }
        #endif
    }

    private var state: ChatState {
        var state = ChatState(id: chat, title: row?.title ?? localized("Yeni sohbet"), standing: row?.standing ?? .new, entries: book.entries, helpers: book.helpers, question: book.question)
        (state.needsKey, state.hasPicture) = (book.needsKey, steps != nil)
        return state
    }

    /// How the last request was done, if that can be drawn.
    private var steps: DrawnSteps? {
        assistant.chats.requests(of: chat).last.flatMap(UUID.init(uuidString:)).flatMap { assistant.trails.of(turn: $0) == nil ? nil : DrawnSteps(id: $0) }
    }

    private var last: LastAnswer {
        guard case let .told(answer)? = book.entries.last?.kind else { return .plain }
        return LastAnswer(isRead: assistant.isReading && assistant.status == answer, hasPlaces: assistant.hasPlaces(in: answer))
    }

    private func composer(at now: Date) -> ComposerState {
        let trust = assistant.trust.current(at: now), others = assistant.chats.standing.filter { $0.key != chat }.values
        return ComposerState(
            thinker: assistant.thinker, fullTrust: trust.mode == .full ? trust.end : nil,
            // what is added only the agent in this app can read, and that one has no hands without the tunnel
            tray: Build.hasTunnel ? draft.tray : AttachmentTray(items: []),
            others: .init(underWay: others.count, asking: others.count { if case .asking = $0 { true } else { false } }),
            listensOn: assistant.isListeningOn && assistant.talkedIn == chat
        )
    }

    private var actions: ChatActions {
        ChatActions(
            back: back,
            manage: { deed in
                guard let row else { return }
                switch deed {
                case .rename: (name, renamed) = (row.title, row)
                case .move: isMoving = true
                case .delete: doomed = row
                }
            },
            openSteps: { drawn = steps },
            send: {
                let sent = words
                // what is added stays in the field until he says what he wants with it
                guard !sent.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
                words = ""
                // what is added goes with a request of its own, and stays in the field until this one is over
                assistant.write(sent, with: assistant.chats.request(in: chat) == nil ? draft.take() : nil, in: chat)
            },
            // he may be speaking to another chat
            stop: { if assistant.phase == .listening, assistant.talkedIn == chat { assistant.stop() } else { assistant.stop(in: chat) } },
            talk: { Task { await talk() } },
            answer: { assistant.answer($0, in: chat) },
            attach: draft.act,
            openVault: { sheet = .vault },
            chooseThinker: { sheet = .brain },
            endFullTrust: { assistant.trust = assistant.trust.with(.smart, until: nil) },
            openOthers: back,
            copy: Clipboard.lend,
            readAloud: assistant.readAloud,
            hush: assistant.hush,
            showOnMap: assistant.showOnMap,
            picture: { await assistant.chats.picture($0, of: chat) }
        )
    }

    private func move(to group: ChatGroup.ID?) {
        assistant.chats.move(chat, to: group)
        sheet = nil
    }

    private func talk() async {
        // here his finger says that he is done, and never that he calls
        if assistant.phase == .listening { return await assistant.endSentence() }
        do { try await assistant.listen(in: chat) } catch { problem = Assistant.reason(for: error) }
    }
}

extension Assistant {
    /// Who thinks, for the field of a chat.
    var thinker: ComposerState.Thinker {
        if alone.isOn || here.isAlone() { return .init(name: mind.shown ?? localized("Beyin seç"), effort: mind.choice.effort?.name) }
        return .init(name: brains.used.map { Brains.name(of: $0.model) } ?? localized("Mac'in"), effort: brains.used?.effort.flatMap(ThinkingEffort.init)?.name)
    }
}
