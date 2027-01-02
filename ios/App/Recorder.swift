import AVFoundation
import AVFAudio
import Foundation

/// Writes video and sound into one file, and keeps both going when the screen is locked.
///
/// iOS would put the app to sleep the moment the screen goes dark, and the camera with it. Two things hold it awake:
/// the `audio` background mode of the app, and an active audio session that never stops — the silent loop of
/// `silence.caf` is what keeps a session of the category `.playAndRecord` from being closed while locked.
/// The capture session itself runs on its own serial queue and writes to a file, so it needs no screen at all.
@MainActor
@Observable
final class Recorder: NSObject {
    enum Problem: LocalizedError {
        case noCamera, noMicrophone, notAllowed

        var errorDescription: String? {
            switch self {
            case .noCamera: "Bu telefonda kamera bulunamadı."
            case .noMicrophone: "Bu telefonda mikrofon bulunamadı."
            case .notAllowed: "Kamera ve mikrofon izni gerekiyor. Ayarlar > Freefall'dan aç, sonra yeniden dene."
            }
        }
    }

    static let shared = Recorder()

    private(set) var isRecording = false
    /// Which camera the last recording used, so the page can show it.
    private(set) var isFront = false
    private(set) var lastSaved: URL?
    private(set) var savedCount = 0
    private(set) var problem: String?

    // The session and its outputs live on `work`; all start/stop calls are serialized on `work`.
    nonisolated(unsafe) private let session = AVCaptureSession()
    nonisolated(unsafe) private let movie = AVCaptureMovieFileOutput()
    private let work = DispatchQueue(label: "dev.freefall.recorder")
    private var silence: AVAudioPlayer?
    private var watchers: [NSObjectProtocol] = []

    private override init() {
        super.init()
        refreshSavedCount()
        watchInterruptions()
    }

    private static var recordings: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("Kayitlar", isDirectory: true)
    }

    private func refreshSavedCount() {
        let dir = Self.recordings
        savedCount = (try? FileManager.default.contentsOfDirectory(atPath: dir.path).count) ?? 0
    }

    /// Starts a recording. It does not stop when the screen is locked; anything that stops it is said in `problem`.
    func begin(front: Bool) async {
        guard !isRecording else { return }
        do {
            try await permissions()
            let url = Self.newFile()
            try FileManager.default.setAttributes(
                [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication], ofItemAtPath: url.deletingLastPathComponent().path
            )
            holdTheSessionAlive()
            try await withCheckedThrowingContinuation { (cont: CheckedContinuation<Void, Error>) in
                work.async {
                    do {
                        try self.configureOnWork(front: front)
                        if !self.session.isRunning { self.session.startRunning() }
                        self.movie.startRecording(to: url, recordingDelegate: self)
                        cont.resume()
                    } catch {
                        cont.resume(throwing: error)
                    }
                }
            }
            isFront = front
            isRecording = true
        } catch {
            releaseAudio()
            let reason = (error as? Problem).flatMap(\.errorDescription) ?? error.localizedDescription
            problem = reason
        }
    }

    /// Ends it. The capture session and audio hold stay alive until the delegate confirms the file is finalized.
    func end() {
        guard isRecording else { return }
        work.async {
            if self.movie.isRecording {
                self.movie.stopRecording()
            } else {
                if self.session.isRunning { self.session.stopRunning() }
                Task { @MainActor in self.finishStopped() }
            }
        }
    }

    /// Clears what went wrong, so the page can show it once.
    func hush() { problem = nil }

    private func permissions() async throws {
        let video = AVCaptureDevice.authorizationStatus(for: .video)
        let audio = AVCaptureDevice.authorizationStatus(for: .audio)
        if video == .notDetermined || audio == .notDetermined {
            async let askedForVideo = AVCaptureDevice.requestAccess(for: .video)
            async let askedForAudio = AVCaptureDevice.requestAccess(for: .audio)
            _ = await (askedForVideo, askedForAudio)
        }
        guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized,
              AVCaptureDevice.authorizationStatus(for: .audio) == .authorized else { throw Problem.notAllowed }
    }

    nonisolated private func configureOnWork(front: Bool) throws {
        guard let camera = AVCaptureDevice.DiscoverySession(
            deviceTypes: [.builtInWideAngleCamera], mediaType: .video, position: front ? .front : .back
        ).devices.first else { throw Problem.noCamera }
        guard let mic = AVCaptureDevice.default(for: .audio) else { throw Problem.noMicrophone }

        session.beginConfiguration()
        // the audio session below is held by hand, so that it survives the lock
        session.automaticallyConfiguresApplicationAudioSession = false
        for input in session.inputs { session.removeInput(input) }
        let videoInput: AVCaptureDeviceInput
        let micInput: AVCaptureDeviceInput
        do {
            videoInput = try AVCaptureDeviceInput(device: camera)
            micInput = try AVCaptureDeviceInput(device: mic)
        } catch {
            session.commitConfiguration()
            throw Problem.notAllowed
        }
        guard session.canAddInput(videoInput), session.canAddInput(micInput) else {
            session.commitConfiguration()
            throw Problem.notAllowed
        }
        session.addInput(videoInput)
        session.addInput(micInput)
        if !session.outputs.contains(movie) { session.addOutput(movie) }
        if let connection = movie.connection(with: .video), connection.isVideoStabilizationSupported {
            connection.preferredVideoStabilizationMode = .standard
        }
        session.commitConfiguration()
    }

    /// The hold that keeps iOS from putting the app to sleep when the screen locks: an active audio session,
    /// and a silent loop coming out of it. Without it the capture stops the moment the display goes dark.
    private func holdTheSessionAlive() {
        let sound = AVAudioSession.sharedInstance()
        do {
            try sound.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothHFP, .mixWithOthers])
            try sound.setActive(true, options: .notifyOthersOnDeactivation)
        } catch {
            problem = error.localizedDescription
        }
        if silence == nil, let url = Bundle.main.url(forResource: "silence", withExtension: "caf") {
            let player = try? AVAudioPlayer(contentsOf: url)
            player?.numberOfLoops = -1
            player?.volume = 0.02
            player?.play()
            silence = player
        }
    }

    private func releaseAudio() {
        silence?.stop()
        silence = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func finishStopped() {
        isRecording = false
        releaseAudio()
        refreshSavedCount()
    }

    /// A call or another app may take the microphone; iOS 27 then says, by a resumption recommendation,
    /// when the recording may carry on. A media reset cannot be carried on: the file is saved up to that
    /// moment and the page says so.
    private func watchInterruptions() {
        let center = NotificationCenter.default
        watchers.append(
            center.addObserver(forName: AVAudioSession.resumptionRecommendationNotification, object: nil, queue: .main) { [weak self] note in
                guard let context = note.userInfo?[AVAudioSession.resumptionContextKey] as? AVAudioSession.ResumptionContext,
                      context.recommendation == .shouldResume else { return }
                Task { @MainActor in self?.carryOn() }
            }
        )
        watchers.append(
            center.addObserver(forName: AVAudioSession.mediaServicesWereResetNotification, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in
                    guard let self, self.isRecording else { return }
                    self.end()
                    self.problem = "Ses sistemi sıfırlandı; kayıt o anda dosyaya yazıldı."
                }
            }
        )
    }

    private func carryOn() {
        guard isRecording else { return }
        holdTheSessionAlive()
        work.async {
            if !self.session.isRunning { self.session.startRunning() }
        }
    }

    /// A new file under Documents/Kayitlar, readable while the screen is locked.
    private static func newFile() -> URL {
        let dir = recordings
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let hour = DateFormatter()
        hour.dateFormat = "yyyyMMdd-HHmmss"
        let stamp = hour.string(from: .now)
        var url = dir.appendingPathComponent("kayit-\(stamp).mov")
        var count = 2
        while FileManager.default.fileExists(atPath: url.path) {
            url = dir.appendingPathComponent("kayit-\(stamp)-\(count).mov")
            count += 1
        }
        return url
    }
}

extension Recorder: AVCaptureFileOutputRecordingDelegate {
    nonisolated func fileOutput(
        _ output: AVCaptureFileOutput, didFinishRecordingTo outputFileURL: URL, from connections: [AVCaptureConnection], error: Error?
    ) {
        work.async {
            if self.session.isRunning { self.session.stopRunning() }
        }
        Task { @MainActor in
            if let error {
                self.problem = "Kayıt tamamlanamadı: \(error.localizedDescription)"
            } else {
                self.lastSaved = outputFileURL
            }
            self.finishStopped()
        }
    }
}
