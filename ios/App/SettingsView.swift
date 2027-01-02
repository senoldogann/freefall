import AlarmKit
import Looks
import Reflex
import SwiftUI

/// Fills the page "Ayarlar" of the package with what holds on this phone, and shows the pages behind it.
struct SettingsView: View {
    let assistant: Assistant
    /// A plan that he starts goes on in its chat.
    let showChat: () -> Void
    @AppStorage(Mouth.isLoudKey) private var isLoud = true
    @AppStorage(Voice.key) private var voice = Voice.chosen
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @State private var phone: OnPhone
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    init(assistant: Assistant, showChat: @escaping () -> Void) {
        self.assistant = assistant
        self.showChat = showChat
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
                case .vault: VaultPage(assistant: assistant)
                case .buttons: ButtonsPage()
                case .permissions: PermissionsPage(phone: phone)
                case .alarms: AlarmsPage(phone: phone)
                case .plans: if assistant.isByItself { PhonePlansPage(assistant: assistant, showChat: showChat) } else { PlansPage(assistant: assistant) }
                }
            }
        }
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
            plans: assistant.isByItself
                ? .current((assistant.phonePlans?.plans ?? []).map { $0.plan.forLater(known: assistant.hands.arrivals.known) })
                : assistant.planBook.listing(known: assistant.hands.arrivals.known)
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
                Button(isEditing ? localized("Bitti") : localized("Düzenle")) { withAnimation { isEditing.toggle() } }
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
            .modifier(Removal(title: localized("Alarm silinsin mi?"), word: localized("Sil"), doomed: $doomed, name: { $0.confirmation }, remove: remove))
            .alert(localized("Alarm silinmedi"), isPresented: .constant(problem != nil), presenting: problem) { _ in
                Button(localized("Tamam")) { problem = nil }
            } message: { Text($0) }
    }

    private func remove(_ one: ForLater) {
        do {
            if try !phone.silence(one) { problem = localized("Bu alarm artık yok ya da değişti. Bir daha bak.") }
        } catch { problem = error.localizedDescription }
    }
}

/// What is planned, as a page of its own.
struct PlansHome: View {
    let assistant: Assistant
    let showChat: () -> Void

    var body: some View {
        NavigationStack { if assistant.isByItself { PhonePlansPage(assistant: assistant, showChat: showChat) } else { PlansPage(assistant: assistant) } }
    }
}

private struct PlansPage: View {
    let assistant: Assistant
    @State private var doomed: Plan?
    @State private var isEditing = false
    @State private var hasChanged = false

    var body: some View {
        let book = assistant.planBook
        let known = assistant.hands.arrivals.known
        PlansScreen(plans: book.listing(known: known), removal: book.note, isMacThere: assistant.isMacThere, isAlone: assistant.alone.isOn, isEditing: isEditing) { one in
            doomed = book.rows.first { $0.forLater(known: known) == one }
        }
        .toolbar { EditingItem(isEmpty: book.rows.isEmpty || !book.canChange, isEditing: $isEditing) }
        .modifier(Removal(title: localized("Plan silinsin mi?"), word: localized("Sil"), doomed: $doomed, name: { $0.forLater(known: assistant.hands.arrivals.known).confirmation }) { hasChanged = !assistant.change($0, .remove) })
        .alert(localized("Plan silinmedi"), isPresented: $hasChanged) { Button(localized("Tamam")) {} } message: { Text(localized("Bu sırada liste değişti ya da Mac'inle bağlantı koptu. Bir daha bak.")) }
    }
}

/// What this phone has planned by itself.
private struct PhonePlansPage: View {
    let assistant: Assistant
    /// He sees there how it goes, and is asked there.
    let showChat: () -> Void
    @State private var doomed: PhonePlan?
    @State private var isEditing = false
    @State private var isKept = false
    @Environment(\.openURL) private var openURL

    var body: some View {
        let plans = assistant.phonePlans
        PhonePlansScreen(
            state: PhonePlansState(plans, known: assistant.hands.arrivals.known, atTheMac: assistant.planBook.listing(known: assistant.hands.arrivals.known).rows, canTell: assistant.canTellPlans), isEditing: isEditing,
            actions: PhonePlansActions(start: start, remove: { doomed = $0 }, allow: allow)
        )
        .toolbar { EditingItem(isEmpty: plans?.plans.isEmpty != false, isEditing: $isEditing) }
        .modifier(Removal(title: localized("Plan silinsin mi?"), word: localized("Sil"), doomed: $doomed, name: { "\($0.task), \($0.when)" }) { isKept = !remove($0) })
        .alert(localized("Plan silinmedi"), isPresented: $isKept) { Button(localized("Tamam")) {} } message: { Text(localized("Şu anda bir iş yapılıyor olabilir. Bitince yeniden dene.")) }
        // a time may come while he looks at it
        .task {
            while !Task.isCancelled {
                assistant.lookAtPlans()
                try? await Task.sleep(for: .seconds(20))
            }
        }
    }

    private func remove(_ one: PhonePlan) -> Bool {
        guard let plan = assistant.phonePlans?.plans.first(where: { String($0.id) == one.id })?.plan else { return false }
        return assistant.change(plan, .remove)
    }

    private func start(_ one: DuePlan) {
        guard let due = assistant.phonePlans?.due.first(where: { String($0.plan) == one.id }) else { return }
        assistant.startPlan(due.time)
        showChat()
    }

    private func allow() {
        Task {
            if await !assistant.allowPlans(), let settings = URL(string: UIApplication.openNotificationSettingsURLString) { openURL(settings) }
        }
    }
}

extension PhonePlansState {
    init(_ kept: KeptPlans?, known: Set<String>?, atTheMac: [ForLater], canTell: Bool) {
        let plans = (kept?.plans ?? []).map(\.plan).map { PhonePlan(id: String($0.id), task: $0.task, when: Watched.when(Days.written($0.when), of: $0.watch, known: known)) }
        self.init(
            due: (kept?.due ?? []).compactMap { due in plans.first { $0.id == String(due.plan) }.map { DuePlan(plan: $0, until: Self.clock(due.until)) } },
            troubles: (kept?.troubles ?? []).map { PlanTrouble(id: "\($0.plan) \($0.at)", task: $0.task, at: Self.day($0.at), kind: $0.isUncertain ? .uncertain : .missed) },
            plans: plans, atTheMac: atTheMac, canTell: canTell
        )
    }

    /// "08.30" of "2026-12-29T08:30:00"
    private static func clock(_ time: String) -> String { Days.written(String(time.dropFirst(11).prefix(5))) }

    /// "Bugün 08.00", "Dün 08.00"
    private static func day(_ time: String) -> String {
        let reader = DateFormatter(), writer = DateFormatter()
        (reader.locale, reader.dateFormat) = (Locale(identifier: "en_US_POSIX"), "yyyy-MM-dd")
        (writer.locale, writer.dateStyle, writer.timeStyle, writer.doesRelativeDateFormatting) = (Language.now.locale, .long, .none, true)
        let day = reader.date(from: String(time.prefix(10))).map(writer.string) ?? ""
        return "\(day) \(clock(time))".capitalizedFirst
    }
}

private extension PlanBook {
    func listing(known: Set<String>?) -> PlanListing {
        let plans = rows.map { $0.forLater(known: known) }
        return isCurrent ? .current(plans) : hasSeenList ? .saved(plans) : .unseen
    }

    var note: PlanRemovalNote? {
        switch change {
        case let .waiting(asked) where asked.kind == .remove: .waiting
        case let .uncertain(asked) where asked.kind == .remove: .uncertain
        case .waiting, .uncertain, nil: nil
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
            Button(localized("Vazgeç"), role: .cancel) {}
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
    func forLater(known: Set<String>?) -> ForLater { ForLater(id: String(id), title: task, detail: Watched.when(Days.written(when), of: watch, known: known)) }
}

private extension Permission {
    var name: String { String(describing: self) }

    @MainActor static var states: [PermissionState] {
        allCases.map { PermissionState(id: $0.name, title: $0.title, glyph: $0.glyph, answer: $0.isGiven ? .given : $0.canBeAsked ? .open : .refused) }
    }
}
