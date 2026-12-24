import AVFoundation

/// Says the result out loud and, between hearing and answering, keeps the app awake with silence.
@MainActor
final class Mouth: NSObject, AVSpeechSynthesizerDelegate {
    private let synthesizer = AVSpeechSynthesizer()
    private var waiting: CheckedContinuation<Void, Never>?
    private var silence: AVAudioPlayer?

    override init() {
        super.init()
        synthesizer.delegate = self
    }

    static let isLoudKey = "isLoud"

    func say(_ text: String) async {
        guard UserDefaults.standard.object(forKey: Self.isLoudKey) as? Bool ?? true else { return }
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice
        await withCheckedContinuation { continuation in
            waiting = continuation
            synthesizer.speak(utterance)
        }
    }

    func hush() {
        synthesizer.stopSpeaking(at: .immediate)
    }

    /// iOS puts an app in the background to sleep unless it plays or records something.
    func holdBreath() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio, options: [.mixWithOthers])
        try? AVAudioSession.sharedInstance().setActive(true)
        silence = try? AVAudioPlayer(data: Self.oneSecondOfSilence)
        silence?.numberOfLoops = -1
        silence?.play()
    }

    func breatheOut() {
        silence?.stop()
        silence = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        Task { @MainActor in self.resume() }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        Task { @MainActor in self.resume() }
    }

    private func resume() {
        waiting?.resume()
        waiting = nil
    }

    /// The best Turkish voice on the phone; better ones can be downloaded in Settings.
    private static var voice: AVSpeechSynthesisVoice? {
        AVSpeechSynthesisVoice.speechVoices().filter { $0.language == "tr-TR" }.max { $0.quality.rawValue < $1.quality.rawValue }
    }

    /// A WAV file: 8000 samples of nothing, one second.
    private static let oneSecondOfSilence: Data = {
        let bytes: UInt32 = 16_000
        var file = Data("RIFF".utf8)
        func append(_ number: UInt32) { withUnsafeBytes(of: number.littleEndian) { file.append(contentsOf: $0) } }
        func append(_ number: UInt16) { withUnsafeBytes(of: number.littleEndian) { file.append(contentsOf: $0) } }
        append(36 + bytes)
        file.append(Data("WAVEfmt ".utf8))
        append(UInt32(16)) // length of what follows
        append(UInt16(1)) // plain samples
        append(UInt16(1)) // one channel
        append(UInt32(8_000)) // samples a second
        append(bytes)
        append(UInt16(2)) // bytes a sample
        append(UInt16(16)) // bits a sample
        file.append(Data("data".utf8))
        append(bytes)
        file.append(Data(count: Int(bytes)))
        return file
    }()
}
