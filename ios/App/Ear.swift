import AVFoundation
import Looks
import Reflex
import Speech
import Synchronization
import UIKit

/// Turns what the owner says into text, on the phone. Nothing is recorded.
@MainActor
final class Ear {
    enum Failure: Error {
        /// iOS did not open the microphone, usually because the app is not in front.
        case closed(String)
        /// Something that goes before us has it, as a phone call does. In front it is no different (four of four tries, 2026-12-28).
        case busy
        case notAllowed
        case noDictation
        /// The app would have to come to the front for it, which iOS does not allow on a locked phone.
        case locked
        /// Behind other apps nobody could see that it listens, because the island cannot be shown.
        case unseen
        /// There is none here, as in a simulator.
        case noMicrophone
    }

    /// How loud it is right now, from 0 to 1.
    private(set) var level: Float = 0
    /// When somebody was last heard speaking. The words come a fifth of a second later than this.
    private(set) var lastVoice = ContinuousClock.now
    private var lastSound = ContinuousClock.now
    /// Only quiet audio received since the last voice. A stopped microphone contributes nothing.
    private var quiet = Duration.zero
    /// The microphone gives nothing any more, not even silence: iOS stops it when headphones come or go.
    var isDeaf: Bool { .now - lastSound > .seconds(1) }
    static let voice: Float = 0.4
    /// How loud the loudest and the quietest piece of this sentence were. Whoever speaks softly may stay below `voice`.
    private var loudest: Float = 0
    private var quietest: Float = 1
    /// What became of the sound of this sentence. For the log, when nothing was understood.
    private(set) var hearing = Hearing.silence
    /// Why a piece of it could not be made ready for the recognizer, the first time that happened.
    private(set) var loss: (any Error)?
    /// For the log: numbers and the kind of microphone, never what was said.
    var loudnessNote: String {
        let microphone = AVAudioSession.sharedInstance().currentRoute.inputs.first?.portType.rawValue ?? "none"
        return "loudest=\(Int(loudest * 100)) quietest=\(Int(quietest * 100)) voice=\(Int(Self.voice * 100)) microphone=\(microphone)"
    }
    /// People, places and apps the owner speaks of, at most 100. Expected words are understood better.
    var names: [String] = []
    /// Everything the last sentence may have been, the likeliest first: a name in another language is often not the first of them.
    private(set) var readings: [String] = []
    #if DEBUG
    /// Speech that is taken for what the microphone hears, as a voice made it, and what to do once it is over.
    var rehearsal: (speech: [Float], end: () -> Void)?
    #endif

    private let microphone = Microphone()
    private var analyzer: SpeechAnalyzer?
    private var input: AsyncStream<AnalyzerInput>.Continuation?
    private var converting: Task<Void, Never>?

    /// Fetches what is needed to understand him, so that the first request does not have to wait for it.
    func prepare() async { _ = try? await Self.transcriber(.progressiveShortDictation) }

    /// What is said in a film up to this second.
    static func written(_ film: AVURLAsset, until end: Double) async throws -> String {
        guard try await !film.loadTracks(withMediaType: .audio).isEmpty else { return "" }
        let transcriber = try await transcriber(.longDictation)
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        let sound = try await AssetInputSequenceProvider.provider(from: film, compatibleWith: [transcriber])
        async let text = transcriber.results.reduce(into: "") { if $1.isFinal { $0 += String($1.text.characters) } }
        do {
            let last = try await analyzer.analyzeSequence(sound.analyzerInputs.prefix { ($0.bufferStartTime?.seconds ?? 0) < end })
            if let last { try await analyzer.finalizeAndFinish(through: last) } else { await analyzer.cancelAndFinishNow() }
        } catch {
            // or nobody would tell the results that no more of them come
            await analyzer.cancelAndFinishNow()
            throw error
        }
        return try await text.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// The dictation of his language. English is that of where he lives if Apple has it, and the American one otherwise.
    private static var dictation: Locale? {
        get async {
            guard Language.now == .english else { return await DictationTranscriber.supportedLocale(equivalentTo: Locale(identifier: "tr-TR")) }
            if let own = await DictationTranscriber.supportedLocale(equivalentTo: Language.now.locale), own.language.languageCode == .english { return own }
            return await DictationTranscriber.supportedLocale(equivalentTo: Locale(identifier: "en-US"))
        }
    }

    private static func transcriber(_ preset: DictationTranscriber.Preset) async throws -> DictationTranscriber {
        guard let locale = await dictation else { throw Failure.noDictation }
        let transcriber = DictationTranscriber(
            locale: locale, contentHints: preset.contentHints, transcriptionOptions: preset.transcriptionOptions,
            reportingOptions: preset.reportingOptions.union([.alternativeTranscriptions]), attributeOptions: preset.attributeOptions
        )
        if let missing = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
            try await missing.downloadAndInstall()
        }
        return transcriber
    }

    /// Everything understood so far, again and again as it grows. Ends when `finish` is called.
    func listen() async throws -> AsyncThrowingStream<String, any Error> {
        // he calls again while he is being answered: behind another app iOS lets nobody make the session active anew ("cannot interrupt others",
        // seen on 2026-12-27), and the microphone of the talk is still open
        try await listen { [self] take in
            if await !microphone.goOn(take) { try await openMicrophone(Microphone.takeSession, take) }
        }
    }

    /// The same right after an answer to what was spoken. The microphone is still open then, unless headphones came or went meanwhile. The session
    /// of that talk is ours, and behind another app iOS lets nobody make one active again ("cannot interrupt others", 2026-12-27), so it is not asked.
    func listenOn() async throws -> AsyncThrowingStream<String, any Error> {
        try await listen { [self] take in
            if await !microphone.goOn(take) { try await openMicrophone({}, take) }
        }
    }

    private func listen(_ open: (@escaping @Sendable (AVReadOnlyAudioPCMBuffer) -> Void) async throws -> Void) async throws -> AsyncThrowingStream<String, any Error> {
        guard Sound.canBeHeard(by: .sharedInstance()) else { throw Failure.noMicrophone }
        if AVAudioApplication.shared.recordPermission == .undetermined, UIApplication.shared.applicationState == .background {
            // iOS gives a button 30 seconds, and the owner may think about its question for longer
            throw Failure.closed("the owner was not asked yet")
        }
        guard await AVAudioApplication.requestRecordPermission() else { throw Failure.notAllowed }
        let (sounds, sound) = AsyncStream<AVReadOnlyAudioPCMBuffer>.makeStream()
        (lastVoice, lastSound) = (.now, .now)
        quiet = .zero
        (loudest, quietest) = (0, 1)
        (hearing, loss) = (.silence, nil)
        // what is said before the recognizer is ready waits in the stream
        #if DEBUG
        if let rehearsal {
            try await open { _ in }
            try rehearse(rehearsal.speech, into: sound, end: rehearsal.end)
        } else {
            try await open {
                sound.yield($0)
                Timing.mark("first sound")
            }
        }
        #else
        try await open { sound.yield($0) }
        #endif
        let transcriber: DictationTranscriber
        let converter: AnalyzerInputConverter
        let (stream, input) = AsyncStream<AnalyzerInput>.makeStream()
        do {
            transcriber = try await Self.transcriber(.progressiveShortDictation)
            // the model stays with iOS, so that the next request finds it ready
            let analyzer = SpeechAnalyzer(modules: [transcriber], options: .init(priority: .userInitiated, modelRetention: .processLifetime))
            if !names.isEmpty {
                let context = AnalysisContext()
                context.contextualStrings = [.general: names]
                // without them he is understood, too
                try? await analyzer.setContext(context)
            }
            try await analyzer.start(inputSequence: stream)
            converter = try await AnalyzerInputConverter.converter(compatibleWith: [transcriber])
            self.analyzer = analyzer
        } catch {
            await microphone.close()
            throw error
        }
        self.input = input

        converting = Task.detached(priority: .userInitiated) { [weak self] in
            for await buffer in sounds {
                let loudness = Self.loudness(of: buffer)
                let converted = Result { try converter.convert(AVAudioPCMBuffer(copying: buffer), at: nil) }
                let milliseconds = Double(buffer.frameLength) / buffer.format.sampleRate * 1_000
                Task { @MainActor in self?.count(loudness, milliseconds, converted.map(\.count)) }
                for piece in (try? converted.get()) ?? [] { input.yield(piece) }
            }
        }

        readings = []
        let results = transcriber.results
        return AsyncThrowingStream { continuation in
            let reading = Task {
                var settled = ""
                var pieces: [[String]] = []
                do {
                    for try await result in results {
                        hearing = hearing.withAnswer()
                        let piece = String(result.text.characters)
                        let all = pieces + [result.alternatives.isEmpty ? [piece] : result.alternatives.map { String($0.characters) }]
                        if result.isFinal { pieces = all }
                        readings = Self.sentences(of: all)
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

    func count(_ loudness: Float, _ milliseconds: Double, _ pieces: Result<Int, any Error>, at now: ContinuousClock.Instant = .now) {
        (level, lastSound) = (loudness, now)
        (loudest, quietest) = (max(loudest, loudness), min(quietest, loudness))
        if loudness > Self.voice { lastVoice = now }
        quiet = loudness < Self.voice ? quiet + .milliseconds(milliseconds) : .zero
        switch pieces {
        case let .success(given): hearing = hearing.with(milliseconds: milliseconds, isLoud: loudness > Self.voice, given: given, isLost: false)
        case let .failure(error):
            hearing = hearing.with(milliseconds: milliseconds, isLoud: loudness > Self.voice, given: 0, isLost: true)
            loss = loss ?? error
        }
    }

    func isOver(isEmpty: Bool, isClear: Bool, since lastWord: ContinuousClock.Instant, patience: Duration, at now: ContinuousClock.Instant) -> Bool {
        var sinceWord = now - lastWord
        // A late correction still gets a quarter second. Count earlier silence only after a voice beyond
        // the opening tap (Hearing.loud), and only as far as both the audio and the clock agree.
        if !isEmpty, !isClear, hearing.loud > 0, hearing.lost == 0, lastSound - lastWord >= .milliseconds(250) {
            sinceWord = max(sinceWord, min(quiet, lastSound - lastVoice))
        }
        return Ending(isEmpty: isEmpty, isClear: isClear, sinceWord: sinceWord, sinceVoice: now - lastVoice, isQuiet: level < Self.voice, patience: patience).isOver
    }

    /// The whole sentence out of the first reading of every piece, out of the second ones, and so on.
    private static func sentences(of pieces: [[String]]) -> [String] {
        (0..<(pieces.map(\.count).max() ?? 0)).map { rank in pieces.map { $0[min(rank, $0.count - 1)] }.joined().trimmingCharacters(in: .whitespacesAndNewlines) }
    }

    /// Behind other apps iOS refuses now and then although the island is there (2026-12-25, 18 s after the last answer). Asked once
    /// more it may agree; otherwise the app has to come to the front for it, which takes a second and a half and is seen.
    private func openMicrophone(_ takeSession: @escaping @Sendable () throws -> Void, _ take: @escaping @Sendable (AVReadOnlyAudioPCMBuffer) -> Void) async throws(Failure) {
        do {
            try await microphone.open(takeSession, take)
        } catch {
            guard case .closed = error, UIApplication.shared.applicationState == .background else { throw error }
            try? await Task.sleep(for: Self.beforeSecondTry)
            // whoever has stopped it meanwhile wants none any more
            guard !Task.isCancelled else { throw error }
            try await microphone.open(takeSession, take)
            Timing.mark("microphone at the second try")
        }
    }

    private static let beforeSecondTry = Duration.milliseconds(150)

    #if DEBUG
    /// Plays speech into the recognizer as fast as somebody would say it, and silence after it.
    private func rehearse(_ speech: [Float], into sound: AsyncStream<AVReadOnlyAudioPCMBuffer>.Continuation, end: @escaping () -> Void) throws {
        guard let format = AVAudioFormat(standardFormatWithSampleRate: Speaker.rate, channels: 1) else { return }
        let size = 2_048
        let pieces = stride(from: 0, to: speech.count + Int(Speaker.rate) * 12, by: size).map { start in
            (0..<size).map { start + $0 < speech.count ? speech[start + $0] : Float.random(in: -0.0005...0.0005) }
        }
        rehearsing = Task {
            let clock = ContinuousClock()
            let start = clock.now
            for (index, piece) in pieces.enumerated() {
                try await Task.sleep(until: start + .seconds(Double((index + 1) * size) / Speaker.rate), clock: clock)
                guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(size)), let channel = buffer.floatChannelData?[0] else { return }
                piece.withUnsafeBufferPointer { channel.update(from: $0.baseAddress!, count: size) }
                buffer.frameLength = AVAudioFrameCount(size)
                sound.yield(AVReadOnlyAudioPCMBuffer(copying: buffer))
                if index == (speech.count - 1) / size { end() }
            }
        }
    }
    private var rehearsing: Task<Void, any Error>?
    #endif

    func finish() async { try? await close()?.finalizeAndFinishThroughEndOfInput() }

    /// Has what was heard so far written down now (`LateWord`).
    func askForWords() async { try? await analyzer?.finalize(through: nil) }

    /// His sentence is over, but the talk may go on after the answer. Until then the microphone stays open and nobody gets what it hears: behind
    /// other apps iOS opens none again that was closed more than 3 s ago (`_CMSUtility_IsAllowedToStartRecording`, iOS 27.2; seen on 2026-12-27).
    func pause() async {
        await microphone.pause()
        try? await letGo()?.finalizeAndFinishThroughEndOfInput()
    }

    /// What was heard so far was only his call. The microphone stays open for what he says now.
    func dropWords() async {
        await microphone.pause()
        let ending = letGo()
        Task { try? await ending?.finalizeAndFinishThroughEndOfInput() }
    }

    /// The talk does not go on. One that somebody listens to stays open.
    func release() { Task { await microphone.closeIfPaused() } }

    /// Nobody wants to know what was said. Without a word the recognizer may never come to its end, so nobody waits for it.
    func hangUp() async {
        let ending = await close()
        Task { try? await ending?.finalizeAndFinishThroughEndOfInput() }
    }

    /// The microphone is free afterwards. Returns the recognizer, which still has to end.
    private func close() async -> SpeechAnalyzer? {
        await microphone.close()
        return letGo()
    }

    private func letGo() -> SpeechAnalyzer? {
        #if DEBUG
        rehearsing?.cancel()
        rehearsal = nil
        #endif
        converting?.cancel()
        converting = nil
        level = 0
        input?.finish()
        input = nil
        // the next one may begin while this one is still ending
        defer { analyzer = nil }
        return analyzer
    }

    private nonisolated static func loudness(of buffer: AVReadOnlyAudioPCMBuffer) -> Float {
        guard buffer.frameLength > 0, case let .float(samples) = buffer.channelData(0) else { return 0 }
        var sum: Float = 0
        for index in samples.indices { sum += samples[index] * samples[index] }
        let decibels = 10 * log10(max(sum / Float(samples.count), 1e-9))
        return min(max((decibels + 50) / 40, 0), 1)
    }
}

extension Ear.Failure {
    /// Why iOS did not open the microphone.
    init(opening error: any Error) {
        let error = error as NSError
        self = error.domain == NSOSStatusErrorDomain && error.code == AVAudioSession.ErrorCode.insufficientPriority.rawValue ? .busy : .closed("\(error)")
    }
}

/// What the owner reads, in the app and from iOS after a press on a button.
extension Ear.Failure: CustomLocalizedStringResourceConvertible {
    var localizedStringResource: LocalizedStringResource { "\(text)" }

    var text: String {
        switch self {
        case .closed: localized("Mikrofon şu an başka bir uygulamada olabilir.")
        case .busy: localized("Mikrofon şu an bir görüşmede. Bitince yeniden söyle.")
        case .notAllowed: localized("Mikrofona izin vermen gerekiyor: Ayarlar, Uygulamalar, Freefall, Mikrofon.")
        case .noDictation: said("Bu iPhone'da Türkçe dikte bulunamadı.", "I couldn't find English dictation on this iPhone.")
        case .locked: localized("Telefonun kilidini açıp yeniden dene.")
        case .noMicrophone: localized("Burada mikrofon yok. İstediğini yazabilirsin.")
        case .unseen: localized("Düğmeyle dinleyebilmem için Canlı Etkinlikler açık olmalı: Ayarlar, Uygulamalar, Freefall, Canlı Etkinlikler.")
        }
    }
}

/// Opening the microphone takes a quarter of a second, which must not hold up the screen.
private actor Microphone {
    private let queue = DispatchSerialQueue(label: "dev.freefall.microphone", qos: .userInteractive)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }
    /// Made anew for every conversation. One that ran before hands over nothing until half a second after it was started again,
    /// and what is said in that time is lost (iPhone 17 Pro Max, iOS 27.2, 2026-12-25).
    private var engine: AVAudioEngine?
    /// Who gets what it hears. Nil: nobody.
    private final class Taker: Sendable { let take = Mutex<(@Sendable (AVReadOnlyAudioPCMBuffer) -> Void)?>(nil) }
    private let taker = Taker()
    private var limit: Task<Void, Never>?
    /// Whatever else happens, one that nobody listens to does not stay open for longer. As long as this he may be waiting for a long request, and wants
    /// to be heard after it.
    private static let longestPause = Duration.seconds(300)

    static func takeSession() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playAndRecord, mode: .spokenAudio, options: [.defaultToSpeaker, .allowBluetoothHFP, .duckOthers])
        // without it he does not feel that he can speak now; he is heard all the same
        try? session.setAllowHapticsAndSystemSoundsDuringRecording(true)
        try session.setActive(true)
    }

    func open(_ takeSession: @Sendable () throws -> Void, _ take: @escaping @Sendable (AVReadOnlyAudioPCMBuffer) -> Void) throws(Ear.Failure) {
        // one that is still open, because the owner changed their mind twice while it opened, ends first
        close()
        do {
            try takeSession()
            taker.take.withLock { $0 = take }
            let engine = AVAudioEngine()
            self.engine = engine
            let format = engine.inputNode.outputFormat(forBus: 0)
            guard format.sampleRate > 0 else { throw Ear.Failure.closed("no input") }
            try engine.inputNode.installAudioTap(onBus: 0, bufferSize: 2048, format: format) { [taker] buffer, _ in taker.take.withLock { $0 }?(buffer) }
            try engine.start()
        } catch {
            close()
            throw Ear.Failure(opening: error)
        }
    }

    func pause() {
        taker.take.withLock { $0 = nil }
        limit?.cancel()
        limit = Task {
            try? await Task.sleep(for: Self.longestPause)
            if !Task.isCancelled { closeIfPaused() }
        }
    }

    /// False if it is not open any more.
    func goOn(_ take: @escaping @Sendable (AVReadOnlyAudioPCMBuffer) -> Void) -> Bool {
        guard let engine, engine.isRunning else { return false }
        limit?.cancel()
        taker.take.withLock { $0 = take }
        return true
    }

    func closeIfPaused() {
        if taker.take.withLock({ $0 == nil }) { close() }
    }

    func close() {
        limit?.cancel()
        taker.take.withLock { $0 = nil }
        engine?.inputNode.removeTap(onBus: 0)
        engine?.stop()
        engine = nil
    }
}
