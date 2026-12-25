import AVFoundation
import Looks
import SwiftUI

/// Where the owner chooses Freefall for the buttons of his iPhone. iOS lets no app do that for him.
struct ButtonsPage: View {
    var body: some View {
        Page {
            ForEach(PhoneButton.allCases) { button in
                Section {
                    Text(button.way)
                    if button == .camera { CameraAccess() }
                } header: {
                    Label { Header(button.title) } icon: { Sign(button.glyph).foregroundStyle(.soft) }
                } footer: {
                    if let hint = button.hint { Footer(hint) }
                }
            }
        }
        .navigationTitle("Düğmeler")
    }
}

/// Only an app that may use the camera can be chosen for Camera Control. The owner is asked for that here and nowhere else.
private struct CameraAccess: View {
    @State private var status = AVCaptureDevice.authorizationStatus(for: .video)
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        LabeledContent("Kamera izni") {
            if status == .authorized {
                Sign(.check).foregroundStyle(.signalText).accessibilityElement().accessibilityLabel("İzin verildi")
            } else {
                Button("İzin ver", action: allow)
            }
        }
        .onChange(of: scenePhase) { status = AVCaptureDevice.authorizationStatus(for: .video) }
    }

    private func allow() {
        // iOS asks only once; after a no the switch is in Settings
        guard status == .notDetermined else {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
            return
        }
        Task { status = await AVCaptureDevice.requestAccess(for: .video) ? .authorized : .denied }
    }
}

/// The names are those of iOS 27.2 in Turkish, taken from its own text files. Only the minus and the plus on the lock screen
/// are not in there.
private enum PhoneButton: CaseIterable, Identifiable {
    case action, camera, controlCenter, lockScreen, backTap

    var id: Self { self }

    var title: LocalizedStringKey {
        switch self {
        case .action: "Eylem Düğmesi"
        case .camera: "Kamera Denetimi"
        case .controlCenter: "Denetim Merkezi"
        case .lockScreen: "Kilitli Ekran"
        case .backTap: "Arkaya Dokun"
        }
    }

    var glyph: Glyph {
        switch self {
        case .action: .button
        case .camera: .camera
        case .controlCenter: .switches
        case .lockScreen: .lock
        case .backTap: .hand
        }
    }

    var way: LocalizedStringKey {
        switch self {
        case .action: "Ayarlar › Eylem Düğmesi › Denetimler › Bir Denetim Seçin › Freefall'a söyle"
        case .camera: "Ayarlar › Kamera › Kamera Denetimi › Kamera'yı Başlat › Freefall"
        case .controlCenter: "Denetim Merkezi'ni aç › + › Denetim Ekle › Freefall'a söyle"
        case .lockScreen: "Kilitli ekrana basılı tut › Özelleştir › Kilitli Ekran › alttaki düğmelerden birini − ile kaldır › + › Freefall'a söyle"
        case .backTap: "Ayarlar › Erişilebilirlik › Dokunma › Arkaya Dokun › Çift Dokunma › Freefall'a söyle"
        }
    }

    var hint: LocalizedStringKey? {
        switch self {
        case .action: "Telefon kilitliyken de dinler, uygulama açılmaz."
        case .camera: "Freefall bir an görünür, sonra önceki uygulamana dönersin. Kamerayı hiç açmam."
        case .controlCenter: nil
        case .lockScreen: "Telefon kilitliyken yalnızca alarm, sayaç, hatırlatma, saat ve hava işlerini yaparım."
        case .backTap: "İstersen bana \"arkaya dokunmayı ayarla\" de, ben yaparım."
        }
    }
}
