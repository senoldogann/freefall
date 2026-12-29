import AlarmKit
import Looks
import Reflex
import SwiftUI

/// Fills the page "Ayarlar" of the package with what holds on this phone, and shows the pages behind it.
struct SettingsView: View {
    let assistant: Assistant
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @AppStorage(Voice.key) private var voice = Voice.chosen
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @State private var phone: OnPhone
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    init(assistant: Assistant) {
        self.assistant = assistant
        phone = OnPhone(hands: assistant.hands)
    }

    var body: some View {
        NavigationStack {
            // full trust ends by the clock
            TimelineView(.everyMinute) { timeline in
                SettingsScreen(state: state(at: timeline.date), actions: SettingsActions(allow: { phone.allow($0, openURL) }))
            }
            .navigationDestination(for: SettingsPlace.self) { place in
                switch place {
                case .outside: OutsidePage(ownWay: assistant.ownWay)
                case .setup: SetupPage(ownWay: assistant.ownWay, mind: assistant.mind)
                case .pairing: PairingPage(ownWay: assistant.ownWay)
                case .ownKey: OwnKeyPage(mind: assistant.mind)
                case .appearance: AppearanceView()
                case .voice: VoicePage(assistant: assistant)
                case .brain: BrainPage(brains: assistant.brains, isMacThere: assistant.isMacThere)
                case .memory: MemoryView(memory: assistant.memory, isMacThere: assistant.isMacThere)
                case .trust: TrustPage(assistant: assistant)
                case .buttons: ButtonsPage()
                case .permissions: PermissionsPage(phone: phone)
                case .alarms: AlarmsPage(phone: phone)
                case .plans: PlansPage(assistant: assistant)
                }
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) { CloseButton { dismiss() } }
            }
        }
        .presentationDetents([.large])
        .onChange(of: scenePhase) { phone.look() }
        .task {
            phone.look()
            assistant.ownWay.look()
            for await _ in AlarmManager.shared.alarmUpdates { phone.look() }
        }
    }

    private func state(at date: Date) -> SettingsState {
        let trust = assistant.trust.current(at: date)
        return SettingsState(
            connection: Connection(assistant.ownWay.shown(isMacThere: assistant.isMacThere, alone: assistant.shownAlone, mind: assistant.mind.shown)),
            look: look, isLoud: isLoud, voice: voice.name,
            brain: assistant.alone.isOn ? assistant.mind.shown : assistant.brains.used?.provider.name,
            remembered: assistant.memory.rows.count,
            asking: Asking(mode: trust.mode.name, isFullTrust: trust.mode == .full),
            permissions: phone.permissions,
            alarms: phone.alarms.map { $0.forLater(told: phone.hands) },
            plans: assistant.planBook.listing
        )
    }
}

/// Closes a sheet in which everything holds at once, so there is nothing to save.
struct CloseButton: View {
    let close: () -> Void
    @Environment(\.colors) private var colors

    var body: some View { Button(action: close) { Label { Text("Kapat") } icon: { Sign(.close) } }.tint(colors.ink) }
}

/// Starts and ends the editing of a list, as long as there is something in it.
private struct EditingItem: ToolbarContent {
    let isEmpty: Bool
    @Binding var isEditing: Bool

    var body: some ToolbarContent {
        if !isEmpty {
            ToolbarItem(placement: .topBarTrailing) {
                Button(isEditing ? "Bitti" : "Düzenle") { withAnimation { isEditing.toggle() } }
            }
        }
    }
}

/// What iOS knows about alarms and permissions. It does not tell when a permission changes, so it is looked up again.
@MainActor
@Observable
private final class OnPhone {
    let hands: Hands
    private(set) var alarms: AlarmListing<SetAlarm> = .loading
    private(set) var permissions = Permission.states

    init(hands: Hands) { self.hands = hands }

    func look() {
        alarms = AlarmListing(read: hands.alarms)
        permissions = Permission.states
    }

    func allow(_ state: PermissionState, _ openURL: OpenURLAction) {
        guard let permission = Permission.allCases.first(where: { $0.name == state.id }) else { return }
        // iOS asks only once; after a no the switch is in Settings
        guard permission.canBeAsked else {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
            return
        }
        Task {
            await hands.ask(for: permission)
            look()
        }
    }

    func silence(_ one: ForLater) throws -> Bool {
        // it may have rung while he was asked
        alarms = AlarmListing(read: hands.alarms)
        guard let alarm = alarms.rows.first(where: { $0.id.uuidString == one.id }), alarm.forLater(told: hands) == one else { return false }
        try hands.silence(alarm)
        look()
        return true
    }
}

private struct PermissionsPage: View {
    let phone: OnPhone
    @Environment(\.openURL) private var openURL

    var body: some View { PermissionsScreen(permissions: phone.permissions) { phone.allow($0, openURL) } }
}

/// The alarms that were set here, with a question before one is taken away.
private struct AlarmsPage: View {
    let phone: OnPhone
    @State private var doomed: ForLater?
    @State private var problem: String?
    @State private var isEditing = false

    var body: some View {
        AlarmsScreen(alarms: phone.alarms.map { $0.forLater(told: phone.hands) }, isEditing: isEditing) { doomed = $0 }
            .toolbar { EditingItem(isEmpty: phone.alarms.rows.isEmpty, isEditing: $isEditing) }
            .modifier(Removal(title: "Alarm silinsin mi?", word: "Sil", doomed: $doomed, name: { $0.confirmation }, remove: remove))
            .alert("Alarm silinmedi", isPresented: .constant(problem != nil), presenting: problem) { _ in
                Button("Tamam") { problem = nil }
            } message: { Text($0) }
    }

    private func remove(_ one: ForLater) {
        do {
            if try !phone.silence(one) { problem = "Bu alarm artık yok ya da değişti. Bir daha bak." }
        } catch { problem = error.localizedDescription }
    }
}

private struct PlansPage: View {
    let assistant: Assistant
    @State private var doomed: Plan?
    @State private var isEditing = false
    @State private var hasChanged = false

    var body: some View {
        let book = assistant.planBook
        PlansScreen(plans: book.listing, removal: book.note, isMacThere: assistant.isMacThere, isAlone: assistant.alone.isOn, isEditing: isEditing) { one in
            doomed = book.rows.first { $0.forLater == one }
        }
        .toolbar { EditingItem(isEmpty: book.rows.isEmpty || !book.canRemove, isEditing: $isEditing) }
        .modifier(Removal(title: "Plan silinsin mi?", word: "Sil", doomed: $doomed, name: { $0.forLater.confirmation }) { hasChanged = !assistant.cancel($0) })
        .alert("Plan silinmedi", isPresented: $hasChanged) { Button("Tamam") {} } message: { Text("Bu sırada liste değişti ya da Mac'inle bağlantı koptu. Bir daha bak.") }
    }
}

private extension PlanBook {
    var listing: PlanListing {
        let plans = rows.map(\.forLater)
        return isCurrent ? .current(plans) : hasSeenList ? .saved(plans) : .unseen
    }

    var note: PlanRemovalNote? {
        switch removal {
        case .waiting: .waiting
        case .uncertain: .uncertain
        case nil: nil
        }
    }
}

/// Asks before something is taken away.
struct Removal<Item>: ViewModifier {
    let title: String
    let word: String
    @Binding var doomed: Item?
    let name: (Item) -> String
    let remove: (Item) -> Void

    func body(content: Content) -> some View {
        content.alert(title, isPresented: Binding { doomed != nil } set: { if !$0 { doomed = nil } }, presenting: doomed) { one in
            Button(word, role: .destructive) { remove(one) }
            Button("Vazgeç", role: .cancel) {}
        } message: { Text(name($0)) }
    }
}

private extension SetAlarm {
    @MainActor
    func forLater(told hands: Hands) -> ForLater {
        ForLater(id: id.uuidString, title: hands.when(alarm).capitalizedFirst, detail: alarm.label.isEmpty ? nil : alarm.label)
    }
}

private extension Plan {
    var forLater: ForLater { ForLater(id: String(id), title: task, detail: Turkish.dotted(when)) }
}

private extension Permission {
    var name: String { String(describing: self) }

    @MainActor static var states: [PermissionState] {
        allCases.map { PermissionState(id: $0.name, title: String(localized: $0.title), glyph: $0.glyph, answer: $0.isGiven ? .given : $0.canBeAsked ? .open : .refused) }
    }
}
