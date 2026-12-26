import Network
import NetworkExtension
import Observation
import UIKit

/// Takes the owner through the trial.
@MainActor
@Observable
final class Runner {
    enum Step: Equatable {
        case looking, ready, preparing(String), running, ending(String), told, untold(String), failed(String)
    }

    private struct Told: LocalizedError {
        let errorDescription: String?
        init(_ text: String) { errorDescription = text }
    }

    private static let reportKey = "report"

    private(set) var step = Step.looking
    private(set) var status = Trial.Status()
    /// The tunnel ended by itself, which is a result as well.
    private(set) var hasEnded = false

    /// How long he was in other apps since the way opened.
    private var away: TimeInterval = 0
    private var leftAt: Date?
    var next: Trial.Status.Task { status.next(away: away) }

    private var session: NETunnelProviderSession?
    /// What the Mac has not heard yet. Kept, because he may leave this app before Tailscale is back.
    private var report: String? {
        get { UserDefaults.standard.string(forKey: Self.reportKey) }
        set { UserDefaults.standard.set(newValue, forKey: Self.reportKey) }
    }

    /// iOS may have ended this app while he was elsewhere, and the tunnel went on.
    func resume() async {
        guard step == .looking else { return }
        if let manager = try? await NETunnelProviderManager.loadAllFromPreferences().first, let session = manager.connection as? NETunnelProviderSession {
            self.session = session
            step = .running
            await follow()
        } else {
            step = report == nil ? .ready : .untold("")
        }
    }

    func leaves() { if status.isBack { leftAt = leftAt ?? .now } }

    func returns() {
        if let leftAt { away += Date.now.timeIntervalSince(leftAt) }
        leftAt = nil
    }

    func begin() {
        (away, leftAt, status) = (0, nil, Trial.Status())
        step = .preparing("Mac'inden bu telefonun kendi kaydını alıyorum")
        Task {
            do {
                guard await !isOnWiFi() else { throw Told("Wi-Fi açık. Ayarlar'dan kapat ve yeniden başla: ölçmek istediğim, Wi-Fi olmadan ne olduğu.") }
                // before our tunnel is there, because Tailscale ends with it
                let record = try await MacLine.record()
                report = nil
                step = .preparing("iOS şimdi VPN izni soracak. Bu yol yalnızca telefonun kendisine gider, internetin ondan geçmez.")
                do {
                    try await openTunnel()
                    try await begin(with: record)
                } catch {
                    await closeTunnel()
                    throw error
                }
                step = .running
                await follow()
            } catch {
                step = .failed(error.localizedDescription)
            }
        }
    }

    func end() {
        step = .ending("Sonucu topluyorum")
        Task {
            var head = summary
            var log = try? await ask(.log)
            if log == nil {
                head += "THE TUNNEL HAD ENDED BY ITSELF: \(await lastError())\n"
                // what it wrote down is still there, and iOS does not ask again
                if (try? await openTunnel()) != nil { log = try? await ask(.log) }
            }
            report = head + (log.map { String(decoding: $0, as: UTF8.self) } ?? "no log")
            await closeTunnel()
            step = .untold("")
        }
    }

    func tell() {
        guard let report else { return step = .ready }
        step = .ending("Sonucu Mac'ine gönderiyorum")
        Task {
            do {
                try await MacLine.tell(report)
                self.report = nil
                step = .told
            } catch {
                step = .untold(error.localizedDescription)
            }
        }
    }

    private var summary: String {
        let opened = status.openedOver.map { "yes, network \($0.rawValue), \(Int(status.toOpen ?? 0)) ms" } ?? "NO"
        return "SUMMARY opened: \(opened); \(status.tries) tries, ever offline: \(status.wasOffline); ended at step \(next); outage \(status.outage) s; now \(status.phase.rawValue); lost \(status.losses), silent \(status.silences); page \(status.read.map { "\(Int($0)) ms" } ?? "none") (median of \(status.reads.count)); locked meanwhile: \(status.hasBeenLocked); \(status.megabytes) MB; iOS \(UIDevice.current.systemVersion)\n"
    }

    private func follow() async {
        while step == .running {
            if let data = try? await ask(.status), let new = try? JSONDecoder().decode(Trial.Status.self, from: data) {
                if new.openedOver != nil, status.openedOver == nil { UINotificationFeedbackGenerator().notificationOccurred(.success) }
                status = new
            }
            hasEnded = [.disconnected, .invalid].contains(session?.status)
            try? await Task.sleep(for: .milliseconds(500))
        }
    }

    private func isOnWiFi() async -> Bool {
        for await path in NWPathMonitor(requiredInterfaceType: .wifi) { return path.status == .satisfied }
        return false
    }

    // MARK: the tunnel

    private func openTunnel() async throws {
        let manager = try await NETunnelProviderManager.loadAllFromPreferences().first ?? NETunnelProviderManager()
        let way = NETunnelProviderProtocol()
        way.providerBundleIdentifier = Trial.tunnel
        way.serverAddress = "Bu iPhone"
        way.disconnectOnSleep = false
        manager.protocolConfiguration = way
        manager.localizedDescription = "Freefall Deneme"
        manager.isEnabled = true
        do {
            try await manager.saveToPreferences()
        } catch {
            throw Told("VPN izni verilmedi. Başla'ya yeniden dokun ve İzin Ver'i seç.")
        }
        try await manager.loadFromPreferences()
        try manager.connection.startVPNTunnel()
        for _ in 0..<300 {
            if manager.connection.status == .connected, let session = manager.connection as? NETunnelProviderSession {
                self.session = session
                return
            }
            try await Task.sleep(for: .milliseconds(50))
        }
        throw Told("Tünel 15 saniyede açılmadı. Tailscale'i yeniden aç ve bir daha dene.")
    }

    /// Takes the configuration away as well, so that nothing of the trial is left in the settings.
    private func closeTunnel() async {
        session?.stopTunnel()
        session = nil
        for manager in (try? await NETunnelProviderManager.loadAllFromPreferences()) ?? [] { try? await manager.removeFromPreferences() }
    }

    private func begin(with record: Data) async throws {
        for _ in 0..<2 where (try? await ask(.begin(record: record))) != nil { return }
        _ = try await ask(.begin(record: record))
    }

    private func lastError() async -> String {
        guard let session else { return "no session" }
        return await withCheckedContinuation { told in
            session.fetchLastDisconnectError { told.resume(returning: $0.map { "\($0)" } ?? "no reason given") }
        }
    }

    /// iOS does not promise that a message is ever answered.
    private func ask(_ wish: Trial.Wish) async throws -> Data {
        guard let session, session.status == .connected else { throw Told("Tünel kapalı.") }
        let message = try JSONEncoder().encode(wish)
        return try await withCheckedThrowingContinuation { answer in
            let once = Once(answer)
            Task {
                try? await Task.sleep(for: .seconds(3))
                once.end(.failure(Told("Tünel yanıt vermiyor.")))
            }
            do {
                try session.sendProviderMessage(message) { data in
                    Task { @MainActor in once.end(data.map { .success($0) } ?? .failure(Told("Tünel yanıt vermiyor."))) }
                }
            } catch {
                once.end(.failure(error))
            }
        }
    }

    @MainActor
    private final class Once {
        private var answer: CheckedContinuation<Data, any Error>?
        init(_ answer: CheckedContinuation<Data, any Error>) { self.answer = answer }

        func end(_ result: Result<Data, any Error>) {
            answer?.resume(with: result)
            answer = nil
        }
    }
}
