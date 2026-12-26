import NetworkExtension
import Observation
import UIKit

/// Takes the owner through the trial.
@MainActor
@Observable
final class Runner {
    enum Step: Equatable {
        case ready, preparing(String), running, ending, told(String), untold(String), failed(String)
    }

    private(set) var step = Step.ready
    private(set) var status = Trial.Status()
    private(set) var report = UserDefaults.standard.string(forKey: "report") ?? ""

    private var session: NETunnelProviderSession?

    func begin() {
        step = .preparing("Mac'inden bu telefonun kendi kaydını alıyorum")
        Task {
            do {
                // before our tunnel is there, because Tailscale ends with it
                let record = try await MacLine.record()
                step = .preparing("VPN izni istiyorum. Yalnızca bu telefonun kendisine giden bir yol, internetin ondan geçmez.")
                try await openTunnel()
                _ = try await ask(.begin(record: record))
                step = .running
                await follow()
            } catch {
                await closeTunnel()
                step = .failed(error.localizedDescription)
            }
        }
    }

    func end() {
        step = .ending
        Task {
            if let log = try? await ask(.log) {
                report = summary + String(decoding: log, as: UTF8.self)
                UserDefaults.standard.set(report, forKey: "report")
            }
            await closeTunnel()
            await tell()
        }
    }

    func tell() async {
        step = .ending
        do {
            try await MacLine.tell(report)
            step = .told("Sonuç Mac'inde. Bu uygulamayı silebilirsin.")
        } catch {
            step = .untold(error.localizedDescription)
        }
    }

    private var summary: String {
        "trial: phase \(status.phase.rawValue), open after \(status.toOpen.map { "\(Int($0)) ms" } ?? "never"), median page \(status.read.map { "\(Int($0)) ms" } ?? "none") of \(status.reads.count), lost \(status.losses) times, \(status.megabytes) MB, iOS \(UIDevice.current.systemVersion)\n"
    }

    private func follow() async {
        while step == .running {
            if let data = try? await ask(.status), let new = try? JSONDecoder().decode(Trial.Status.self, from: data) {
                if new.phase != status.phase, new.phase == .open { UINotificationFeedbackGenerator().notificationOccurred(.success) }
                status = new
            }
            try? await Task.sleep(for: .milliseconds(500))
        }
    }

    // MARK: the tunnel

    private struct Shut: LocalizedError { var errorDescription: String? { "Tünel açılmadı. VPN iznini verdin mi?" } }

    private func openTunnel() async throws {
        let manager = try await NETunnelProviderManager.loadAllFromPreferences().first ?? NETunnelProviderManager()
        let way = NETunnelProviderProtocol()
        way.providerBundleIdentifier = Trial.tunnel
        way.serverAddress = "Bu iPhone"
        way.disconnectOnSleep = false
        manager.protocolConfiguration = way
        manager.localizedDescription = "Freefall Deneme"
        manager.isEnabled = true
        try await manager.saveToPreferences()
        try await manager.loadFromPreferences()
        try manager.connection.startVPNTunnel()
        for _ in 0..<300 {
            if manager.connection.status == .connected, let session = manager.connection as? NETunnelProviderSession {
                self.session = session
                return
            }
            try await Task.sleep(for: .milliseconds(50))
        }
        throw Shut()
    }

    /// Takes the configuration away as well, so that nothing of the trial is left in the settings.
    private func closeTunnel() async {
        session?.stopTunnel()
        session = nil
        for manager in (try? await NETunnelProviderManager.loadAllFromPreferences()) ?? [] { try? await manager.removeFromPreferences() }
    }

    private func ask(_ wish: Trial.Wish) async throws -> Data {
        guard let session else { throw Shut() }
        let message = try JSONEncoder().encode(wish)
        return try await withCheckedThrowingContinuation { answer in
            do {
                try session.sendProviderMessage(message) { data in
                    if let data { answer.resume(returning: data) } else { answer.resume(throwing: Shut()) }
                }
            } catch {
                answer.resume(throwing: error)
            }
        }
    }
}
