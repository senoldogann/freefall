import AVFoundation
import Looks
import SwiftUI
import WidgetKit

/// Fills the page "Düğmelerle başlat" of the package with what iOS tells about the buttons of this phone.
struct ButtonsPage: View {
    @State private var placed: Int?
    @State private var camera = CameraPermission.answer
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ButtonsScreen(
            state: ButtonsState(placed: placed, camera: camera, opensWhenLocked: Assistant.shared.trust.opensWhenAsked == true),
            opened: nil,
            actions: ButtonsActions(allowCamera: allowCamera)
        )
        // the owner comes back from the settings of iOS with something changed
        .task(id: scenePhase) {
            camera = CameraPermission.answer
            // nil is shown as not known
            placed = try? await ControlCenter.shared.currentControls().count
        }
    }

    private func allowCamera() {
        // iOS asks only once; after a no the switch is in Settings
        guard camera == .open else {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
            return
        }
        Task {
            _ = await AVCaptureDevice.requestAccess(for: .video)
            camera = CameraPermission.answer
        }
    }
}

/// Only an app that may use the camera can be chosen for Camera Control. Freefall never opens it.
private enum CameraPermission {
    static var answer: PermissionState.Answer {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: .given
        case .notDetermined: .open
        default: .refused
        }
    }
}
