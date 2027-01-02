import Foundation
import UserNotifications

/// One thing that iOS says at a time, without this app running. What the plan is about does not stand on the lock screen, where others read it.
struct PlanAlert: Equatable, Sendable {
    static let prefix = "plan-"
    /// iOS keeps no more of them for an app, and drops the others without a word (Apple's engineer, developer.apple.com/forums/thread/811171).
    static let most = 64

    let id: String
    /// In the calendar and the time zone in which the phone is then.
    let time: DateComponents
    let repeats: Bool

    /// All that iOS has to say for these plans, and the numbers of those for which there is no room any more. A plan is announced for all its days or not at all.
    static func all(for plans: [KeptPlans.Row]) -> (alerts: [PlanAlert], left: [Int]) {
        plans.reduce(into: ([], [])) { result, plan in
            let alerts = plan.slots.compactMap { PlanAlert($0, of: plan) }
            if alerts.count == plan.slots.count, result.0.count + alerts.count <= most { result.0 += alerts } else { result.1.append(plan.id) }
        }
    }

    /// The number of the plan in the name of an alert.
    static func plan(in id: String) -> Int? { id.hasPrefix(prefix) ? id.dropFirst(prefix.count).split(separator: "-").first.flatMap { Int($0) } : nil }

    init?(_ slot: KeptPlans.Slot, of plan: KeptPlans.Row) {
        var time = DateComponents(hour: slot.hour, minute: slot.minute)
        switch slot.kind {
        case .daily: break
        case .weekly:
            guard let day = slot.day, (1...7).contains(day) else { return nil }
            // for iOS the week begins on Sunday
            time.weekday = day % 7 + 1
        case .once:
            guard let parts = slot.date?.split(separator: "-").map({ Int($0) }), parts.count == 3, let year = parts[0], let month = parts[1], let day = parts[2] else { return nil }
            (time.year, time.month, time.day) = (year, month, day)
        }
        // the time is in the name, so that one for another time is another one
        id = "\(Self.prefix)\(plan.id)-\(slot.date ?? slot.day.map(String.init) ?? "daily")-\(slot.hour)-\(slot.minute)"
        self.time = time
        repeats = slot.kind != .once
    }
}

/// Has iOS announce the plans, and hears when he touches what it said.
@MainActor
final class PlanBell: NSObject, UNUserNotificationCenterDelegate {
    enum Leave { case given, refused, notAsked }

    private let center = UNUserNotificationCenter.current()
    var onTouch: (Int) -> Void = { _ in }

    /// Before the app has started, or iOS does not tell which touch has started it.
    override init() {
        super.init()
        center.delegate = self
    }

    private func touched(_ plan: Int) { onTouch(plan) }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        guard let plan = PlanAlert.plan(in: response.notification.request.identifier) else { return }
        await touched(plan)
    }

    /// Also while he looks at the app.
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions { [.banner, .list, .sound] }

    func leave() async -> Leave {
        switch await center.notificationSettings().authorizationStatus {
        case .notDetermined: .notAsked
        case .denied: .refused
        default: .given
        }
    }

    /// iOS asks him once. After a no the switch is in its settings.
    func ask() async -> Bool { (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false }

    /// Has just these announced from now on. What was said before is over with that.
    func set(_ alerts: [PlanAlert]) async throws {
        let waiting = await center.pendingNotificationRequests().map(\.identifier).filter { $0.hasPrefix(PlanAlert.prefix) }
        center.removePendingNotificationRequests(withIdentifiers: waiting.filter { id in !alerts.contains { $0.id == id } })
        for alert in alerts where !waiting.contains(alert.id) {
            let trigger = UNCalendarNotificationTrigger(dateMatching: alert.time, repeats: alert.repeats)
            // one for a single time stays in the list until it is started or too late
            guard trigger.nextTriggerDate() != nil else { continue }
            try await center.add(UNNotificationRequest(identifier: alert.id, content: Self.content, trigger: trigger))
        }
    }

    /// Says at once that a plan is ready, for one whose place he has just reached.
    func say(plan: Int) async throws {
        try await center.add(UNNotificationRequest(identifier: "\(PlanAlert.prefix)\(plan)-arrived", content: Self.content, trigger: nil))
    }

    /// He has started, paused or taken away what the others were about, or it is too late for it.
    func clear(but due: Set<Int>) async {
        let said = await center.deliveredNotifications().map(\.request.identifier).filter { id in PlanAlert.plan(in: id).map { !due.contains($0) } ?? false }
        center.removeDeliveredNotifications(withIdentifiers: said)
    }

    private static var content: UNNotificationContent {
        let content = UNMutableNotificationContent()
        content.title = localized("Bir planın hazır")
        content.body = localized("Başlatmak için dokun")
        content.sound = .default
        return content
    }
}
