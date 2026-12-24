import Foundation
import Observation
import UIKit

/// What the owner asked for and what came of it.
struct Turn: Identifiable, Codable, Equatable {
    let id: UUID
    let request: String
    let result: String
    let hasWorked: Bool
    let date: Date
}

/// One conversation at a time: listen, pass it to the Mac, say what came of it.
@MainActor
@Observable
final class Assistant {
    static let shared = Assistant()

    private(set) var phase: Phase = .idle
    private(set) var heard = ""
    private(set) var status = ""
    /// Steps taken for the request at hand.
    private(set) var steps = 0
    private(set) var isMacThere = false
    private(set) var past: [Turn] = []

    @ObservationIgnored private let link = Link()
    @ObservationIgnored private let ear = Ear()
    @ObservationIgnored private let mouth = Mouth()
    @ObservationIgnored private let island = Island()
    @ObservationIgnored private var hearing: Task<Void, Never>?

    /// A sentence is over when nothing new was understood for this long and it is quiet.
    private static let pause = Duration.milliseconds(1_000)
    private static let mostSilence = Duration.seconds(8)

    var level: Float { ear.level }

    private init() {
        past = (try? JSONDecoder().decode([Turn].self, from: Data(contentsOf: Self.file))) ?? []
        link.onMessage = { [weak self] in self?.take($0) }
        link.onChange = { [weak self] in self?.isMacThere = $0 }
    }

    /// Lets the Mac in. Call whenever the app comes to life.
    func wake() { link.open() }

    /// Call when the app is on the screen for the first time.
    func prepare() async { await ear.prepare() }

    /// Returns as soon as the microphone is open; the rest happens by itself. Asked again, it stops waiting for more.
    func listen() async throws {
        if phase == .listening { return await ear.finish() }
        if phase == .working { stop() }
        wake()
        mouth.hush()
        heard = ""
        show(.listening, "")
        do {
            follow(try await ear.listen())
            link.send(.note("listening, app is \(Self.place)"))
        } catch {
            link.send(.note("not listening, app is \(Self.place): \(error)"))
            show(.idle, "")
            island.end(after: .zero)
            throw error
        }
    }

    func ask(_ request: String) {
        let request = request.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !request.isEmpty, !phase.isBusy else { return }
        wake()
        heard = request
        hearing = Task { await handOver() }
    }

    func stop() {
        hearing?.cancel()
        hearing = nil
        if phase == .working { link.send(.stop) }
        Task { await ear.finish() }
        mouth.hush()
        mouth.breatheOut()
        show(.idle, "")
        island.end(after: .zero)
    }

    private func follow(_ words: AsyncThrowingStream<String, any Error>) {
        hearing = Task {
            let clock = ContinuousClock()
            var lastNews = clock.now
            let watch = Task {
                while !Task.isCancelled {
                    try await Task.sleep(for: .milliseconds(100))
                    let silence = clock.now - lastNews
                    if heard.isEmpty ? silence > Self.mostSilence : (silence > Self.pause && ear.level < 0.4) { return await ear.finish() }
                }
            }
            do {
                for try await text in words where text != heard {
                    heard = text
                    lastNews = clock.now
                    link.send(.hearing(text))
                    island.show(.listening, text)
                }
            } catch {
                status = "Seni duyamadım."
            }
            watch.cancel()
            guard !Task.isCancelled else { return }
            await handOver()
        }
    }

    private func handOver() async {
        guard !heard.isEmpty else {
            show(.idle, status)
            return island.end(after: .zero)
        }
        steps = 0
        mouth.holdBreath()
        show(.working, heard)
        for _ in 0..<50 where !link.isConnected { try? await Task.sleep(for: .milliseconds(100)) }
        guard !Task.isCancelled else { return }
        guard link.isConnected else { return finish(.failed, "Mac'ine ulaşamıyorum. Açık ve bağlı mı?") }
        link.send(.task(heard))
    }

    private func take(_ message: FromMac) {
        if let request = message.request {
            heard = request
            phase = .working
        }
        switch message.type {
        case .ready: break
        case .working:
            guard phase == .working else { return }
            steps += 1
            show(.working, message.text)
        case .done, .answer: finish(.landed, message.text)
        case .failed: finish(.failed, message.text)
        }
    }

    private func finish(_ result: Phase, _ text: String) {
        guard phase == .working else { return }
        show(result, text)
        past = Array(([Turn(id: UUID(), request: heard, result: text, hasWorked: result == .landed, date: .now)] + past).prefix(50))
        try? JSONEncoder().encode(past).write(to: Self.file, options: [.atomic, .completeFileProtectionUnlessOpen])
        hearing = Task {
            await mouth.say(text)
            mouth.breatheOut()
            island.end(after: .seconds(5))
        }
    }

    private func show(_ phase: Phase, _ text: String) {
        self.phase = phase
        status = text
        if phase != .idle, let problem = island.show(phase, text) { link.send(.note("no island: \(problem)")) }
    }

    private static var place: String {
        switch UIApplication.shared.applicationState {
        case .active: "in front"
        case .inactive: "inactive"
        case .background: "in the background"
        @unknown default: "somewhere"
        }
    }

    private static let file = URL.applicationSupportDirectory.appending(path: "past.json")
}
