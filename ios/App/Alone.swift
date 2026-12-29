import Foundation

/// Whether the owner wants the phone to do everything by itself, with no Mac in it. Only he changes it, on the page "Dışarıda".
struct Alone: Codable, Equatable {
    var isOn: Bool
    /// The Mac has heard it and gone. Until then it is rung for, because one that has not heard it goes on in the phone.
    var hasMacHeard: Bool
    /// The Mac has gone, and what it has learned did not come along, or not all of it. Nil in what was saved before.
    var isLeftBehind: Bool?

    /// What he reads under the switch about that.
    var missing: String? { isLeftBehind == true ? "Mac'in öğrendikleri telefona geçmedi. Kapatıp yeniden aç." : nil }

    static let no = Alone(isOn: false, hasMacHeard: false)

    /// What a request is told that the phone alone cannot do.
    enum Lack: Equatable {
        /// Its own hands are not there.
        case hands
        /// Mobile data is the only network, where iOS opens no new way, such as after a restart.
        case shutOut
        /// Nobody who thinks can be asked.
        case thought
        /// Somebody could be asked, and the engine did not begin all the same.
        case beginning
        /// The Mac has been told and is not out of the phone yet.
        case macStillThere

        var text: String {
            switch self {
            case .hands: "Ekrana ulaşamıyorum. Ayarlar'da “Dışarıda” sayfasına bak."
            case .shutOut: "Telefonun kapısı kapalı. Uçak modunu birkaç saniye aç, sonra kapat ve yeniden söyle."
            case .thought: "Bunun için düşünmem gerekiyor. Ayarlar'da Beyin sayfasından anahtarına bak."
            case .beginning: "Bende bir aksilik oldu, isteğine başlayamadım. Anahtarında bir sorun yok. Freefall'ı kapatıp yeniden aç."
            case .macStillThere: "Mac'in telefondan daha çıkmadı. Birazdan yeniden söyle."
            }
        }
    }

    // MARK: keeping it

    private static let key = "alone"

    static func load() -> Alone {
        UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(Alone.self, from: $0) } ?? .no
    }

    func save() {
        guard let data = try? JSONEncoder().encode(self) else { return }
        UserDefaults.standard.set(data, forKey: Self.key)
    }
}
