import AudioToolbox
import UIKit

/// What he feels while another app is in front, or nothing of ours but a small sign in the island. In front the page has feedback of its own.
@MainActor
enum Nudge {
    /// The microphone is open: speak now. The short tap that iOS gives for a peek; Apple does not document its number, and nothing depends on it.
    static func listens() { play(1519) }

    /// Nobody listens, or nothing was heard.
    static func failed() { play(kSystemSoundID_Vibrate) }

    /// A question is still waiting for him.
    static func waits() { play(kSystemSoundID_Vibrate) }

    private static func play(_ sound: SystemSoundID) {
        if UIApplication.shared.applicationState != .active { AudioServicesPlaySystemSound(sound) }
    }
}
