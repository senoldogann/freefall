/// All that the page "Düğmelerle başlat" shows, as a plain value.
public struct ButtonsState: Equatable, Sendable {
    /// How often the owner has placed the control "Freefall'a söyle". iOS does not say where. Nil if it says nothing.
    public var placed: Int?
    /// Only an app that may use the camera can be chosen for Camera Control.
    public var camera: PermissionState.Answer
    /// Whether whoever holds the locked phone can have it opened by speaking (page "Ne kadar sorayım?").
    public var opensWhenLocked: Bool

    public init(placed: Int?, camera: PermissionState.Answer, opensWhenLocked: Bool) {
        self.placed = placed
        self.camera = camera
        self.opensWhenLocked = opensWhenLocked
    }

    /// Never more than iOS tells: it is not known whether it counts every place.
    var control: RowLabel {
        let label = RowLabel("Freefall'a söyle").sign(.down)
        return switch placed {
        case nil: label.detail("Nereye ekleyeceğini aşağıdan seç")
        case 0: label.value("Henüz eklenmedi").detail("Nereye ekleyeceğini aşağıdan seç")
        case let count?: label.value("\(count) yere eklendi").detail("Hangi yerlere eklendiğini iOS söylemiyor")
        }
    }
}

/// Where the owner can have a touch of the phone start Freefall. iOS lets no app set that up for him.
///
/// The names are those of iOS 27.2 in Turkish, taken from its own text files. Only the minus and the plus on the lock screen are
/// not in there.
public enum PhoneButton: CaseIterable, Identifiable, Sendable {
    case action, controlCenter, lockScreen, camera, backTap, phrase

    public var id: Self { self }

    /// Those that take the control "Freefall'a söyle".
    static let forControl: [PhoneButton] = [.action, .controlCenter, .lockScreen]

    var title: String {
        switch self {
        case .action: "Eylem Düğmesi"
        case .controlCenter: "Denetim Merkezi"
        case .lockScreen: "Kilitli Ekran"
        case .camera: "Kamera Denetimi"
        case .backTap: "Arkaya Dokun"
        case .phrase: "Bir söz"
        }
    }

    var glyph: Glyph {
        switch self {
        case .action: .button
        case .controlCenter: .switches
        case .lockScreen: .lock
        case .camera: .camera
        case .backTap: .hand
        case .phrase: .voice
        }
    }

    /// At most three.
    var steps: [String] {
        switch self {
        case .action: ["Ayarlar'da “Eylem Düğmesi”ni aç", "“Denetimler”e geç, “Bir Denetim Seçin”e dokun", "“Freefall'a söyle” denetimini seç"]
        case .controlCenter: ["Denetim Merkezi'ni aç, + işaretine dokun", "“Denetim Ekle”ye dokun", "“Freefall'a söyle” denetimini seç"]
        case .lockScreen: ["Kilitli ekrana basılı tut, “Özelleştir”e, sonra “Kilitli Ekran”a dokun", "Alttaki düğmelerden birini − ile kaldır", "+ işaretine dokun, “Freefall'a söyle” denetimini seç"]
        case .camera: ["Ayarlar'da “Kamera”yı, sonra “Kamera Denetimi”ni aç", "“Kamera'yı Başlat” seçeneğine dokun", "Freefall'ı seç"]
        case .phrase: ["Ayarlar'da “Erişilebilirlik”i, sonra “Vokal Kestirmeler”i aç", "“Freefall'a seslen” kestirmesini seç", "Sözünü üç kez söyle"]
        case .backTap: ["Ayarlar'da “Erişilebilirlik”i, sonra “Dokunma”yı aç", "“Arkaya Dokun”a, sonra “Çift Dokunma”ya dokun", "“Freefall'a söyle” kestirmesini seç"]
        }
    }

    var hint: String? {
        switch self {
        case .action: "Telefon kilitliyken de dinler, uygulama açılmaz."
        case .controlCenter, .lockScreen: nil
        case .camera: "Freefall bir an görünür, sonra önceki uygulamana dönersin. Düğmeye bastığında kamera açılmaz."
        case .phrase: "Telefon başka konuşmaları da bu söz sanabilir. Bana söylenmediyse sessiz kalırım. “Ses” sayfasında kapatabilirsin."
        case .backTap: "İstersen bana “arkaya dokunmayı ayarla” de, ben yaparım."
        }
    }
}

/// What the owner can do on the page "Düğmelerle başlat".
@MainActor
public struct ButtonsActions {
    /// Has iOS ask for the camera, or opens its settings if it was refused.
    let allowCamera: () -> Void

    public init(allowCamera: @escaping () -> Void) { self.allowCamera = allowCamera }

    /// For a picture, which nobody can press.
    public static let none = ButtonsActions(allowCamera: {})
}
