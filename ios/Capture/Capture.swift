import AVKit
import ExtensionKit
import LockedCameraCapture
import SwiftUI

/// What iOS shows on a locked phone when Camera Control is pressed. It can neither listen nor know which look is worn: iOS
/// gives it neither the network nor the app's files. So it passes the press on to the app, which iOS opens after Face ID.
@main
struct Capture: LockedCameraCaptureExtension {
    var body: some LockedCameraCaptureExtensionScene {
        LockedCameraCaptureUIScene { Passing(session: $0) }
    }
}

private struct Passing: View {
    let session: LockedCameraCaptureSession
    @State private var isRefused = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if isRefused {
                Button(action: pass) {
                    Text("Kilidi açınca dinlerim. Dokun, bir daha deneyeyim.")
                        .font(.title3.weight(.semibold))
                        .multilineTextAlignment(.center)
                        .padding(32)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .foregroundStyle(.white)
            }
        }
        // iOS ends a capture extension soon that does not answer to the button
        .onCameraCaptureEvent(defaultSoundDisabled: true) { if $0.phase == .ended, isRefused { pass() } }
        .task { pass() }
    }

    private func pass() {
        isRefused = false
        Task {
            do {
                try await session.openApplication(for: NSUserActivity(activityType: NSUserActivityTypeLockedCameraCapture))
            } catch {
                isRefused = true
            }
        }
    }
}
