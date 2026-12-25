import AVFoundation
import Speech

/// Turns what the owner says into text, on the phone. Nothing is recorded.
@MainActor
final class Ear {
    enum Failure: Error {
        /// iOS did not open the microphone, usually because the app is not in front.
        case closed(String)
        case notAllowed
        case noTurkish
    }

    /// How loud it is right now, from 0 to 1.
    private(set) var level: Float = 0
    /// People, places and apps the owner speaks of, at most 100. Expected words are understood better.
    var names: [String] = []
    #if DEBUG
    /// Pieces of sound that came from the microphone, to see in a test that it is alive.
    private(set) var pieces = 0
    #endif

    private let engine = AVAudioEngine()
    private var analyzer: SpeechAnalyzer?
    private var input: AsyncStream<AnalyzerInput>.Continuation?
    private var converting: Task<Void, Never>?

    /// Fetches what is needed to understand Turkish, so that the first request does not have to wait for it.
    func prepare() async { _ = try? await Self.transcriber() }

    private static func transcriber() async throws -> DictationTranscriber {
        guard let locale = await DictationTranscriber.supportedLocale(equivalentTo: Locale(identifier: "tr-TR")) else { throw Failure.noTurkish }
        let transcriber = DictationTranscriber(locale: locale, preset: .progressiveShortDictation)
        if let missing = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
            try await missing.downloadAndInstall()
        }
        return transcriber
    }

    /// Everything understood so far, again and again as it grows. Ends when `finish` is called.
    func listen() async throws -> AsyncThrowingStream<String, any Error> {
        guard await AVAudioApplication.requestRecordPermission() else { throw Failure.notAllowed }
        let transcriber = try await Self.transcriber()
        do { try openMicrophone() } catch { throw Failure.closed("\(error)") }

        let format = engine.inputNode.outputFormat(forBus: 0)
        guard format.sampleRate > 0 else { throw Failure.closed("no input") }
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        if !names.isEmpty {
            let context = AnalysisContext()
            context.contextualStrings = [.general: names]
            // without them he is understood, too
            try? await analyzer.setContext(context)
        }
        let (stream, input) = AsyncStream<AnalyzerInput>.makeStream()
        try await analyzer.start(inputSequence: stream)
        self.analyzer = analyzer
        self.input = input

        let (sounds, sound) = AsyncStream<AVReadOnlyAudioPCMBuffer>.makeStream()
        do {
            try engine.inputNode.installAudioTap(onBus: 0, bufferSize: 2048, format: format) { buffer, _ in sound.yield(buffer) }
            try engine.start()
        } catch {
            await finish()
            throw Failure.closed("\(error)")
        }
        converting = Task.detached(priority: .userInitiated) { [weak self] in
            guard let converter = try? await AnalyzerInputConverter.converter(compatibleWith: [transcriber]) else { return input.finish() }
            for await buffer in sounds {
                let loudness = Self.loudness(of: buffer)
                Task { @MainActor in
                    self?.level = loudness
                    #if DEBUG
                    self?.pieces += 1
                    #endif
                }
                for piece in (try? converter.convert(AVAudioPCMBuffer(copying: buffer), at: nil)) ?? [] { input.yield(piece) }
            }
        }

        let results = transcriber.results
        return AsyncThrowingStream { continuation in
            let reading = Task {
                var settled = ""
                do {
                    for try await result in results {
                        let piece = String(result.text.characters)
                        if result.isFinal { settled += piece }
                        continuation.yield((result.isFinal ? settled : settled + piece).trimmingCharacters(in: .whitespacesAndNewlines))
                    }
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: error)
                }
            }
            continuation.onTermination = { _ in reading.cancel() }
        }
    }

    func finish() async {
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        converting?.cancel()
        converting = nil
        level = 0
        input?.finish()
        input = nil
        // the next one may begin while this one is still ending
        let ending = analyzer
        analyzer = nil
        try? await ending?.finalizeAndFinishThroughEndOfInput()
    }

    private func openMicrophone() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playAndRecord, mode: .spokenAudio, options: [.defaultToSpeaker, .allowBluetoothHFP, .duckOthers])
        try session.setActive(true)
    }

    private nonisolated static func loudness(of buffer: AVReadOnlyAudioPCMBuffer) -> Float {
        guard buffer.frameLength > 0, case let .float(samples) = buffer.channelData(0) else { return 0 }
        var sum: Float = 0
        for index in samples.indices { sum += samples[index] * samples[index] }
        let decibels = 10 * log10(max(sum / Float(samples.count), 1e-9))
        return min(max((decibels + 50) / 40, 0), 1)
    }
}
