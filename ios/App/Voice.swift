import AVFoundation
import FreefallVoice
import Looks
import Synchronization

/// Who speaks.
enum Voice: String, CaseIterable, Sendable {
    case ela = "female_2"
    case defne = "female_1"
    case lale = "female_3"
    case mert = "male_2"
    case kaan = "male_3"
    /// EMA Lightning, a network of its own.
    case ema
    /// The one that comes with every iPhone.
    case yelda

    static let key = "voice"

    /// The owner's choice, or the best one that is on this phone.
    static var chosen: Self { best(of: all, wanted: UserDefaults.standard.string(forKey: key).flatMap(Self.init)) }

    static func best(of here: [Self], wanted: Self?) -> Self { here.first { $0 == wanted } ?? here[0] }

    /// Those that are on this phone. The ones of our own speak Turkish only.
    static var all: [Self] { allCases.filter { $0.isHere && ($0 == .yelda || Language.now == .turkish) } }

    private var isHere: Bool {
        switch self {
        case .ela, .defne, .lale, .mert, .kaan: Speaker.has("model.gguf")
        case .ema: Speaker.has("ema.safetensors")
        case .yelda: true
        }
    }

    var name: String {
        switch self {
        case .ela: "Ela"
        case .defne: "Defne"
        case .lale: "Lale"
        case .mert: "Mert"
        case .kaan: "Kaan"
        case .ema: "Ema"
        case .yelda: said("Yelda", "iPhone")
        }
    }

    var character: String {
        switch self {
        case .ela: localized("Sıcak ve dostça")
        case .defne: localized("Parlak ve enerjik")
        case .lale: localized("Özgüvenli ve net")
        case .mert: localized("Genç ve enerjik")
        case .kaan: localized("Tok ve kararlı")
        case .ema: localized("Doğal ve akıcı")
        case .yelda: localized("iPhone'un kendi sesi")
        }
    }
}

/// Makes Turkish speech on the phone itself. The weights take up to 180 MB, so they are only in memory while somebody talks
/// to Freefall.
actor Speaker {
    struct Failure: Error, CustomStringConvertible { let description: String }

    /// Made by `voice/` on the Mac and copied here once; `tools/voice.sh` does both.
    private static let folder = URL.applicationSupportDirectory.appending(path: "Voice")
    static func has(_ file: String) -> Bool { FileManager.default.fileExists(atPath: folder.appending(path: file).path(percentEncoded: false)) }

    /// Samples in a second, the same for every voice, so that nothing has to change when the voice does.
    static let rate = 48_000.0

    // the work blocks its thread, so it gets one of its own
    private let queue = DispatchSerialQueue(label: "dev.freefall.voice", qos: .userInitiated)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }
    private var voice: OpaquePointer?
    private var name = ""

    /// Has this voice in memory and no other.
    func open(_ name: String) throws {
        guard voice == nil || name != self.name else { return }
        close()
        voice = try Self.attempt { freefall_voice_open(Self.folder.path(percentEncoded: false), name, 1, &$0) }
        self.name = name
    }

    func close() {
        freefall_voice_close(voice)
        voice = nil
    }

    /// Hands over the sound as soon as it is made, until `take` has enough.
    func say(_ text: String, as name: String, take: @escaping @Sendable (UnsafeBufferPointer<Float>) -> Bool) throws {
        try open(name)
        let voice = voice
        try withUnsafePointer(to: take) { take in
            try Self.attempt { why in
                let isSaid = freefall_voice_say(voice, text, { samples, count, context in
                    guard let take = context?.assumingMemoryBound(to: (@Sendable (UnsafeBufferPointer<Float>) -> Bool).self) else { return false }
                    return take.pointee(UnsafeBufferPointer(start: samples, count: count))
                }, UnsafeMutableRawPointer(mutating: take), &why)
                return isSaid ? () : nil
            }
        }
    }

    /// Runs a call into the library, which says why when it has nothing to give back.
    private static func attempt<Result>(_ call: (inout UnsafeMutablePointer<CChar>?) -> Result?) throws -> Result {
        var why: UnsafeMutablePointer<CChar>?
        defer { freefall_voice_forget(why) }
        guard let result = call(&why) else { throw Failure(description: why.map { String(cString: $0) } ?? "no reason given") }
        return result
    }
}

/// Whether this device has a microphone and a loudspeaker at all. It has to be asked before anything of `AVAudioEngine` is
/// touched: where the audio of iOS does not answer within ten seconds, Apple's library ends the whole app
/// (`AURemoteIO::Initialize`, `_ReportRPCTimeout`, `abort`), and nobody can catch that. A simulator on a Mac without a sound
/// device always ends like this (audit of 2026-12-25; github.com/stablyai/orca/pull/11744 and others).
enum Sound {
    struct Missing: Error {}

    #if targetEnvironment(simulator)
    static func canBeHeard(by session: AVAudioSession) -> Bool { false }
    static func canBeMade(by session: AVAudioSession) -> Bool { false }
    #else
    static func canBeHeard(by session: AVAudioSession) -> Bool { session.isInputAvailable }
    static func canBeMade(by session: AVAudioSession) -> Bool { !session.currentRoute.outputs.isEmpty }
    #endif
}

/// Plays speech while the rest of it is still being made. Opening it takes a fifth of a second, so it is opened before
/// there is anything to say. While it is open iOS leaves the app awake, also in the background.
actor Loudspeaker {
    private struct State {
        var isWanted = false
        /// The answer it is for. Of one before it a piece may still be made when the next one has begun.
        var answer = 0
        /// When everything handed over so far will have been heard.
        var end = ContinuousClock.now
    }

    private let queue = DispatchSerialQueue(label: "dev.freefall.loudspeaker", qos: .userInitiated)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }
    private nonisolated let engine = AVAudioEngine()
    private nonisolated let player = AVAudioPlayerNode()
    private nonisolated let leveler = Loudspeaker.makeLeveler()
    private nonisolated let format: AVAudioFormat
    private nonisolated let state = Mutex(State())
    private var isOpen = false
    /// The sound was taken without a microphone.
    private var isAlone = false
    private var watching: Task<Void, Never>?

    init() {
        // one channel: this does not fail
        format = AVAudioFormat(standardFormatWithSampleRate: Speaker.rate, channels: 1)!
        engine.attach(player)
        engine.attach(leveler)
    }

    /// Short answers come out of the network up to 17 dB softer than long ones; after this it is 3 dB.
    private static func makeLeveler() -> AVAudioUnitEffect {
        let unit = AVAudioUnitEffect(audioComponentDescription: AudioComponentDescription(
            componentType: kAudioUnitType_Effect, componentSubType: kAudioUnitSubType_DynamicsProcessor,
            componentManufacturer: kAudioUnitManufacturer_Apple, componentFlags: 0, componentFlagsMask: 0))
        let settings: [(AudioUnitParameterID, Float)] = [
            (kDynamicsProcessorParam_Threshold, -32), (kDynamicsProcessorParam_HeadRoom, 4), (kDynamicsProcessorParam_ExpansionRatio, 1),
            (kDynamicsProcessorParam_AttackTime, 0.004), (kDynamicsProcessorParam_ReleaseTime, 0.12), (kDynamicsProcessorParam_OverallGain, 17),
        ]
        unit.withAudioUnit { audioUnit in
            for (parameter, value) in settings { AudioUnitSetParameter(audioUnit, parameter, kAudioUnitScope_Global, 0, value, 0) }
        }
        return unit
    }

    /// While the microphone is open.
    func open() throws {
        isAlone = false
        try run()
    }

    private func run() throws {
        guard Sound.canBeMade(by: .sharedInstance()) else { throw Sound.Missing() }
        isOpen = true
        // it stops by itself when the microphone comes or goes, or headphones do
        watching = watching ?? Task { [weak self, engine] in
            for await _ in NotificationCenter.default.notifications(named: .AVAudioEngineConfigurationChange, object: engine) { await self?.reopen() }
        }
        guard !engine.isRunning else { return }
        try engine.connectNode(player, to: leveler, format: format)
        try engine.connectNode(leveler, to: engine.mainMixerNode, format: format)
        try engine.start()
    }

    /// For a conversation without a microphone; the music of other apps goes on. One that began with a microphone keeps what
    /// it has: behind another app iOS does not allow to change it.
    func openAlone() throws {
        if !isOpen {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .spokenAudio, options: [.mixWithOthers])
            try session.setActive(true)
            isAlone = true
        }
        try run()
    }

    private func reopen() {
        guard isOpen, !engine.isRunning else { return }
        try? run()
        if state.withLock({ $0.isWanted }) { try? player.playAudio() }
    }

    /// A microphone is wanted now. Behind another app iOS gives none to whoever plays already without one ("cannot interrupt others"): a request that was written is done and answered
    /// while the app plays, and a press on the button during that was refused (2026-12-31).
    func makeWay() { if isAlone { close() } }

    func close() {
        (isOpen, isAlone) = (false, false)
        engine.stop()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// Something is about to be said. Whoever hands over the sound names it by the number that comes back.
    func begin() throws -> Int {
        if !engine.isRunning { try openAlone() }
        #if DEBUG
        // a silence may have ended while the engine ran
        engine.mainMixerNode.outputVolume = Self.isSilent ? 0 : 1
        Self.spoken.withLock { $0 = Data() }
        #endif
        let answer = state.withLock {
            $0 = State(isWanted: true, answer: $0.answer + 1, end: .now)
            return $0.answer
        }
        try player.playAudio()
        return answer
    }

    /// Takes the next samples. Returns false when nobody wants to hear them any more.
    nonisolated func play(_ samples: UnsafeBufferPointer<Float>, of answer: Int) -> Bool {
        guard let start = samples.baseAddress, state.withLock({ $0.isWanted && $0.answer == answer }),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)), let channel = buffer.floatChannelData?[0]
        else { return false }
        channel.update(from: start, count: samples.count)
        buffer.frameLength = AVAudioFrameCount(samples.count)
        player.scheduleBuffer(buffer, completionHandler: nil)
        #if DEBUG
        Self.spoken.withLock { $0.append(UnsafeRawBufferPointer(samples).bindMemory(to: UInt8.self)) }
        #endif
        state.withLock { $0.end = max($0.end, .now) + .seconds(Double(samples.count) / format.sampleRate) }
        return true
    }

    /// Returns when the last word has been heard.
    nonisolated func drain() async throws {
        #if DEBUG
        if Self.isSilent { try Self.spoken.withLock { $0 }.write(to: .cachesDirectory.appending(path: "spoken.f32")) }
        #endif
        try await Task.sleep(until: state.withLock { $0.end } + .seconds(AVAudioSession.sharedInstance().outputLatency))
    }

    nonisolated func hush() {
        state.withLock { $0.isWanted = false }
        player.stop()
    }

    #if DEBUG
    /// For tests at night: nothing is heard, and what would have been heard is in a file. It ends by itself, because whoever forgets to end it leaves an app that says nothing any more, not even
    /// a question to its owner. A test that takes longer says it once more.
    static var isSilent: Bool {
        get { (UserDefaults.standard.object(forKey: silentUntil) as? Date).map { $0 > .now } ?? false }
        set { UserDefaults.standard.set(newValue ? Date.now.addingTimeInterval(longestSilence) : nil, forKey: silentUntil) }
    }
    static let silentUntil = "silentUntil"
    private static let longestSilence: TimeInterval = 20 * 60
    private static let spoken = Mutex(Data())
    #endif
}
