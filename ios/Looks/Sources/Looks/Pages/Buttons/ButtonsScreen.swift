import SwiftUI

/// The page "Düğmelerle başlat": every way to start by touch, and how to set it up, one opened at a time.
public struct ButtonsScreen: View {
    private let state: ButtonsState
    private let actions: ButtonsActions
    @State private var opened: PhoneButton?

    /// `opened` is the one whose steps are seen at first.
    public init(state: ButtonsState, opened: PhoneButton?, actions: ButtonsActions) {
        self.state = state
        self.actions = actions
        _opened = State(initialValue: opened)
    }

    public var body: some View {
        PageScreen(localized("Düğmelerle başlat")) {
            PageGroup {
                HeroRow(.microphone, title: localized("Bas, dinleyeyim"), detail: localized("Bir daha basarsan cümlen orada biter."), tone: .calm)
            }
            PageGroup(localized("Denetim ekle")) {
                ValueRow(state.control)
                ForEach(PhoneButton.forControl) { button in
                    row(button, RowLabel(button.title).sign(button.glyph))
                }
            }
            PageGroup(localized("Başka yollar")) {
                row(.camera, RowLabel(PhoneButton.camera.title).sign(PhoneButton.camera.glyph).value(state.camera == .given ? nil : localized("İzin gerekiyor")))
                row(.backTap, RowLabel(PhoneButton.backTap.title).sign(PhoneButton.backTap.glyph))
                row(.phrase, RowLabel(PhoneButton.phrase.title).sign(PhoneButton.phrase.glyph))
            }
            PageGroup(localized("Telefon kilitliyken")) {
                if state.opensWhenLocked {
                    StatusLine(.warning, localized("Kilidi açıp her işi yaparım, telefonu eline alan başkası için de. Bunu “Ne kadar sorayım?” sayfasında kapatabilirsin."), tone: .urgent)
                } else {
                    StatusLine(.lock, localized("Yalnızca alarm, sayaç, anımsatıcı, saat ve hava işlerini yaparım."), tone: .calm)
                }
            }
        }
    }

    private func row(_ button: PhoneButton, _ label: RowLabel) -> some View {
        OpeningRow(label, isOpen: opened == button) { opened = opened == button ? nil : button } inside: {
            if button == .camera { CameraAccess(answer: state.camera, allow: actions.allowCamera) }
            StepList(button.steps)
            if let hint = button.hint { StepNote(hint) }
        }
    }
}

/// Camera permission for the hardware button.
private struct CameraAccess: View {
    let answer: PermissionState.Answer
    let allow: () -> Void

    var body: some View {
        let label = RowLabel(localized("Kamera izni")).sign(.key)
        switch answer {
        case .given: DoneRow(label.value(localized("Verildi")))
        case .open: ButtonRow(label.action(localized("İzin ver")).detail(localized("iOS Freefall'ı ancak bu izinle listeler")), action: allow)
        case .refused: ButtonRow(label.action(localized("Ayarlar'da aç")).detail(localized("iOS Freefall'ı ancak bu izinle listeler")), action: allow)
        }
    }
}
