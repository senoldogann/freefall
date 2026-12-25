import AVFAudio
import MediaPlayer
import UIKit

/// How loud the phone is. iOS gives an app no way to change that but the slider it draws itself, which does not have to be seen.
@MainActor
final class Volume {
    enum Failure: Error { case noSlider, didNotMove }

    private static let steps: Float = 16
    /// iOS tells how loud it is a moment after it was changed.
    private static let patience = Duration.milliseconds(400)
    private let view = MPVolumeView(frame: .zero)

    var now: Float { AVAudioSession.sharedInstance().outputVolume }

    /// Returns when it is so loud.
    func set(_ level: Float) async throws {
        guard let slider = view.subviews.lazy.compactMap({ $0 as? UISlider }).first else { throw Failure.noSlider }
        let start = ContinuousClock.now
        repeat {
            slider.setValue(level, animated: false)
            slider.sendActions(for: .valueChanged)
            try await Task.sleep(for: .milliseconds(20))
            if abs(now - level) <= 1 / Self.steps { return }
        } while ContinuousClock.now - start < Self.patience
        throw Failure.didNotMove
    }
}
