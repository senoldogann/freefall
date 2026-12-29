/// All that the page "Bu telefonla eşleş" shows, as a plain value: iOS lets Freefall read and press on this phone only once the phone is paired with it.
public enum PairingState: Equatable, Sendable {
    case notYet
    /// It stands in Settings under this name until he has agreed, for ten minutes at most.
    case waiting(name: String)
    case done
    case failed(Failure)
    /// iOS ends it by itself, after a new passcode for example.
    case ended

    public enum Failure: Equatable, Sendable {
        case tooLate, noWiFi
        /// He agreed, and iOS lets nobody in all the same.
        case refused
    }

    /// How iOS 27.2 calls its pages in Turkish. What stands there under the name of Freefall is English.
    static func steps(_ name: String) -> [String] {
        [
            "Ayarlar'ı aç, Gizlilik ve Güvenlik'e gir.",
            "En altta Geliştirici Modu'na dokun.",
            "Yalnızca “Pair with \(name)” satırına dokun.",
            "Eşle'ye dokun, sorarsa iPhone parolanı gir.",
            "Buraya dön, “Eşleştik” yazacak.",
        ]
    }

    var hero: Hero {
        switch self {
        case .notYet: Hero(glyph: .phone, title: "Önce eşleşelim", detail: "Bu telefonda ekranı okuyup dokunmam için iOS senin onayını istiyor.", tone: .calm)
        case .waiting: Hero(glyph: .phone, title: "Seni Ayarlar'da bekliyorum", detail: "Bir dakika sürer, on dakikan var.", tone: .calm)
        case .done: Hero(glyph: .check, title: "Eşleştik", detail: "Bir şey yapman gerekmiyor.", tone: .calm)
        case .failed(.tooLate): Hero(glyph: .exclamation, title: "On dakika doldu", detail: "Hazır olduğunda yeniden başlat.", tone: .urgent)
        case .failed(.noWiFi): Hero(glyph: .exclamation, title: "Wi-Fi gerekiyor", detail: "iOS yalnızca Wi-Fi'de eşleştiriyor. Bağlanınca yeniden başlat.", tone: .urgent)
        case .failed(.refused): Hero(glyph: .exclamation, title: "Eşleşme tutmadı", detail: "iOS beni içeri almadı. Bir kez daha deneyelim.", tone: .urgent)
        case .ended: Hero(glyph: .exclamation, title: "Eşleşmemiz silinmiş", detail: "Parolan değişince ya da iPhone güncellenince iOS bunu yapabiliyor. Yeniden eşleşelim.", tone: .urgent)
        }
    }

    struct Hero: Equatable {
        let glyph: Glyph
        let title: String
        let detail: String
        let tone: StatusLine.Tone
    }
}
