import AVFoundation
import Looks
import Reflex
import SwiftUI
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
    nonisolated private let waiting = SystemSpeechWait()

    static let isLoudKey = "isLoud"
    static var isLoud: Bool { UserDefaults.standard.object(forKey: isLoudKey) as? Bool ?? true }

    static let saysStepsKey = "saysSteps"
    /// Whoever has VoiceOver on hears the steps without having asked for it.
    static var saysSteps: Bool { UserDefaults.standard.object(forKey: saysStepsKey) as? Bool ?? UIAccessibility.isVoiceOverRunning }

    var isSaying: Bool { speaking != nil }

    /// For VoiceOver, where nothing of ours says it. Two voices at once nobody understands.
    static func announce(_ text: String) { AccessibilityNotification.Announcement(text).post() }

    /// The microphone is open and takes what a loudspeaker says for the owner's words. Only what goes into an ear may be said then.
    static func announceWhileListening(_ text: String) {
        let ears: [AVAudioSession.Port] = [.headphones, .bluetoothHFP, .bluetoothLE]
        if AVAudioSession.sharedInstance().currentRoute.outputs.allSatisfy({ ears.contains($0.portType) }) { announce(text) }
    }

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
        let loudspeaker = loudspeaker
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
            await loudspeaker.close()
            await speaker.close()
        }
    }

    /// The microphone must not be opened while the last conversation is still being closed.
    func finishClosing() async {
        await closing?.value
        closing = nil
    }

    /// Before the microphone opens behind another app.
    func makeWay() async { await loudspeaker.makeWay() }

    func say(_ text: String) async {
        guard Self.isLoud else { return Self.announce(text) }
        await say(text, as: Voice.chosen)
    }

    /// Also lets the owner hear a voice before choosing it.
    func say(_ text: String, as voice: Voice) async {
        hush()
        let task = Task {
            if voice == .yelda { await sayLikeEveryIPhone(Language.now == .turkish ? Turkish.readable(text) : text) } else { await sayMyself(Turkish.sounded(Turkish.spoken(text)), as: voice) }
        }
        speaking = task
        await task.value
        if speaking == task { speaking = nil }
    }

    func hush() {
        speaking?.cancel()
        speaking = nil
        loudspeaker.hush()
        if waiting.end(nil) { synthesizer.stopSpeaking(at: .immediate) }
    }

    #if DEBUG
    /// Speech for a test, without letting anybody hear it. Our own voices speak Turkish, so on an English phone its own voice speaks.
    func record(_ text: String, as voice: Voice) async throws -> [Float] {
        if Language.now == .english { return await recordLikeEveryIPhone(text) }
        let samples = Mutex<[Float]>([])
        try await speaker.say(Turkish.sounded(Turkish.spoken(text)), as: voice.rawValue) { part in
            samples.withLock { $0 += part }
            return true
        }
        return samples.withLock { $0 }
    }

    private func recordLikeEveryIPhone(_ text: String) async -> [Float] {
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice
        let (parts, part) = AsyncStream<Part>.makeStream()
        synthesizer.write(utterance, toBufferCallback: Self.collect(into: part))
        var (samples, step) = ([Float](), 1.0)
        for await part in parts {
            samples += part.samples
            step = part.rate / Speaker.rate
        }
        return stride(from: 0, to: Double(samples.count - 1), by: step).map { [samples] at in
            let (first, share) = (Int(at), Float(at - at.rounded(.down)))
            return samples[first] * (1 - share) + samples[first + 1] * share
        }
    }

    private struct Part: Sendable {
        let rate: Double
        let samples: [Float]
    }

    /// iOS calls this on a thread of its own, with an empty piece at the end.
    nonisolated private static func collect(into part: AsyncStream<Part>.Continuation) -> @Sendable (AVAudioBuffer) -> Void {
        { buffer in
            guard let buffer = buffer as? AVAudioPCMBuffer, buffer.frameLength > 0 else { return part.finish() }
            let count = Int(buffer.frameLength)
            let samples = buffer.floatChannelData.map { Array(UnsafeBufferPointer(start: $0[0], count: count)) }
                ?? buffer.int16ChannelData.map { UnsafeBufferPointer(start: $0[0], count: count).map { Float($0) / 32_768 } }
            part.yield(Part(rate: buffer.format.sampleRate, samples: samples ?? []))
        }
    }
    #endif

    private func sayMyself(_ text: String, as voice: Voice) async {
        let loudspeaker = loudspeaker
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
        guard !Task.isCancelled, Sound.canBeMade(by: .sharedInstance()) else { return }
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice
        #if DEBUG
        if Loudspeaker.isSilent { utterance.volume = 0 }
        #endif
        await withCheckedContinuation { continuation in
            guard !Task.isCancelled else { continuation.resume(); return }
            waiting.begin(ObjectIdentifier(utterance)) { continuation.resume() }
            synthesizer.speak(utterance)
        }
        withExtendedLifetime(utterance) {}
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        resume(utterance)
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        resume(utterance)
    }

    nonisolated private func resume(_ utterance: AVSpeechUtterance) {
        withExtendedLifetime(utterance) {
            _ = waiting.end(ObjectIdentifier(utterance))
        }
    }

    /// The best voice of his language on the phone; better ones can be downloaded in Settings. Looking for it takes a while.
    private static let voice = Language.now == .turkish ? AVSpeechSynthesisVoice.speechVoices().filter { $0.language == "tr-TR" }.max { $0.quality.rawValue < $1.quality.rawValue } : bestInEnglish

    /// Of several as good, the one of where he lives, then the American one. None that is only a joke.
    private static var bestInEnglish: AVSpeechSynthesisVoice? {
        let own = Language.now.locale.region.map { "en-\($0.identifier)" }
        let rank = { (voice: AVSpeechSynthesisVoice) in (voice.quality.rawValue, voice.language == own ? 2 : voice.language == "en-US" ? 1 : 0) }
        return AVSpeechSynthesisVoice.speechVoices().filter { $0.language.hasPrefix("en-") && !$0.voiceTraits.contains(.isNoveltyVoice) }.max { rank($0) < rank($1) }
    }
}

/// One system utterance owns one completion. Callbacks and hush can race on different threads.
final class SystemSpeechWait: Sendable {
    private struct Entry: Sendable {
        let utterance: ObjectIdentifier
        let resume: @Sendable () -> Void
    }

    private let pending = Mutex<Entry?>(nil)

    @MainActor
    func begin(_ utterance: ObjectIdentifier, resume: @escaping @Sendable () -> Void) {
        // nobody waits for ever, even if somebody forgot to stop the one before
        _ = end(nil)
        pending.withLock { $0 = Entry(utterance: utterance, resume: resume) }
    }

    /// Without an utterance, ends the current wait (hush). Otherwise only that utterance may end it.
    @discardableResult
    func end(_ utterance: ObjectIdentifier?) -> Bool {
        let entry = pending.withLock { current -> Entry? in
            guard let entry = current, utterance == nil || entry.utterance == utterance else { return nil }
            current = nil
            return entry
        }
        entry?.resume()
        return entry != nil
    }
}
