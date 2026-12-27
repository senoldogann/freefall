import AVFoundation
import Reflex
import Synchronization

/// Says the result out loud and, between hearing and answering, keeps the app awake with silence.
@MainActor
final class Mouth: NSObject, AVSpeechSynthesizerDelegate {
    /// Told how fast it was and what went wrong.
    var onNote: (String) -> Void = { _ in }

    private let speaker = Speaker()
    /// Made anew when iOS had to start its audio again: what was made before that stays silent for good.
    private var loudspeaker = Loudspeaker()
    private var speaking: Task<Void, Never>?
    private var closing: Task<Void, Never>?
    /// Only made for whoever chose this voice: that takes a quarter of a second, and the first word to it another one.
    private lazy var synthesizer = {
        let synthesizer = AVSpeechSynthesizer()
        synthesizer.delegate = self
        return synthesizer
    }()
    private var waiting: (utterance: ObjectIdentifier, continuation: CheckedContinuation<Void, Never>)?

    static let isLoudKey = "isLoud"

    override init() {
        super.init()
        Task { [weak self] in
            for await _ in NotificationCenter.default.notifications(named: AVAudioSession.mediaServicesWereResetNotification) {
                self?.loudspeaker = Loudspeaker()
                self?.onNote("the audio of iOS began anew")
            }
        }
    }

    /// The microphone is open: the voice and the loudspeaker are ready before the answer is.
    func getReady() {
        prepare { try await $0.open() }
    }

    /// There is no microphone and the answer will take a while. iOS puts an app in the background to sleep unless it plays
    /// or records something.
    func holdBreath() {
        prepare { try await $0.openAlone() }
    }

    private func prepare(_ open: @escaping @Sendable (Loudspeaker) async throws -> Void) {
        guard let loudspeaker else { return }
        let voice = Voice.chosen
        Task {
            let clock = ContinuousClock()
            let start = clock.now
            do {
                try await open(loudspeaker)
                let isOpen = clock.now
                if voice != .yelda { try await speaker.open(voice.rawValue) }
                onNote("loudspeaker open in \((isOpen - start) / .milliseconds(1)) ms, voice ready in \((clock.now - isOpen) / .milliseconds(1)) ms")
            } catch {
                onNote("not ready to speak: \(error)")
            }
        }
    }

    /// The conversation is over; nothing of it stays in memory.
    func breatheOut() {
        closing = Task {
            await loudspeaker?.close()
            await speaker.close()
        }
    }

    /// The microphone must not be opened while the last conversation is still being closed.
    func finishClosing() async {
        await closing?.value
        closing = nil
    }

    func say(_ text: String) async {
        guard UserDefaults.standard.object(forKey: Self.isLoudKey) as? Bool ?? true else { return }
        await say(text, as: Voice.chosen)
    }

    /// Also lets the owner hear a voice before choosing it.
    func say(_ text: String, as voice: Voice) async {
        hush()
        let task = Task {
            if voice == .yelda { await sayLikeEveryIPhone(Turkish.readable(text)) } else { await sayMyself(Turkish.sounded(Turkish.spoken(text)), as: voice) }
        }
        speaking = task
        await task.value
    }

    func hush() {
        speaking?.cancel()
        speaking = nil
        loudspeaker?.hush()
        if waiting != nil { synthesizer.stopSpeaking(at: .immediate) }
        // iOS does not always call the delegate when it takes the sound away; whoever waits must not wait for ever
        resume()
    }

    #if DEBUG
    /// Speech for a test, without letting anybody hear it.
    func record(_ text: String, as voice: Voice) async throws -> [Float] {
        let samples = Mutex<[Float]>([])
        try await speaker.say(Turkish.sounded(Turkish.spoken(text)), as: voice.rawValue) { part in
            samples.withLock { $0 += part }
            return true
        }
        return samples.withLock { $0 }
    }
    #endif

    private func sayMyself(_ text: String, as voice: Voice) async {
        guard let loudspeaker else { return }
        let clock = ContinuousClock()
        let start = clock.now
        do {
            let answer = try await loudspeaker.begin()
            // it may have been stopped before it began
            try Task.checkCancellation()
            let opened = clock.now
            let (firsts, first) = AsyncStream<ContinuousClock.Instant>.makeStream(bufferingPolicy: .bufferingOldest(1))
            try await speaker.say(text, as: voice.rawValue) { samples in
                let isHeard = loudspeaker.play(samples, of: answer)
                first.yield(.now)
                return isHeard
            }
            let made = clock.now
            first.finish()
            for await first in firsts {
                onNote("speaking after \((first - start) / .milliseconds(1)) ms, \((opened - start) / .milliseconds(1)) of them for the loudspeaker; all made in \((made - start) / .milliseconds(1)) ms")
            }
            try await loudspeaker.drain()
        } catch is CancellationError {
            return
        } catch {
            onNote("cannot speak: \(error)")
        }
    }

    private func sayLikeEveryIPhone(_ text: String) async {
        guard Sound.canBeMade(by: .sharedInstance()) else { return }
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice
        #if DEBUG
        if Loudspeaker.isSilent { utterance.volume = 0 }
        #endif
        guard !Task.isCancelled else { return }
        await withCheckedContinuation { continuation in
            waiting = (ObjectIdentifier(utterance), continuation)
            synthesizer.speak(utterance)
        }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        let id = ObjectIdentifier(utterance)
        Task { @MainActor in self.resume(id) }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        let id = ObjectIdentifier(utterance)
        Task { @MainActor in self.resume(id) }
    }

    /// A late word about an older utterance must not end the wait for a newer one.
    private func resume(_ utterance: ObjectIdentifier) {
        if waiting?.utterance == utterance { resume() }
    }

    private func resume() {
        waiting?.continuation.resume()
        waiting = nil
    }

    /// The best Turkish voice on the phone; better ones can be downloaded in Settings. Looking for it takes a while.
    private static let voice = AVSpeechSynthesisVoice.speechVoices().filter { $0.language == "tr-TR" }.max { $0.quality.rawValue < $1.quality.rawValue }
}
