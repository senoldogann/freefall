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
            localized("Ayarlar'ı aç, Gizlilik ve Güvenlik'e gir."),
            localized("En altta Geliştirici Modu'na dokun."),
            localized("Yalnızca “Pair with \(name)” satırına dokun."),
            localized("Eşle'ye dokun, sorarsa iPhone parolanı gir."),
            localized("Buraya dön, “Eşleştik” yazacak."),
        ]
    }

    var hero: Hero {
        switch self {
        case .notYet: Hero(glyph: .phone, title: localized("Önce eşleşelim"), detail: localized("Bu telefonda ekranı okuyup dokunmam için iOS senin onayını istiyor."), tone: .calm)
        case .waiting: Hero(glyph: .phone, title: localized("Seni Ayarlar'da bekliyorum"), detail: localized("Bir dakika sürer, on dakikan var."), tone: .calm)
        case .done: Hero(glyph: .check, title: localized("Eşleştik"), detail: localized("Bir şey yapman gerekmiyor."), tone: .calm)
        case .failed(.tooLate): Hero(glyph: .exclamation, title: localized("On dakika doldu"), detail: localized("Hazır olduğunda yeniden başlat."), tone: .urgent)
        case .failed(.noWiFi): Hero(glyph: .exclamation, title: localized("Wi-Fi gerekiyor"), detail: localized("iOS yalnızca Wi-Fi'de eşleştiriyor. Bağlanınca yeniden başlat."), tone: .urgent)
        case .failed(.refused): Hero(glyph: .exclamation, title: localized("Eşleşme tutmadı"), detail: localized("iOS beni içeri almadı. Bir kez daha deneyelim."), tone: .urgent)
        case .ended: Hero(glyph: .exclamation, title: localized("Eşleşmemiz silinmiş"), detail: localized("Parolan değişince ya da iPhone güncellenince iOS bunu yapabiliyor. Yeniden eşleşelim."), tone: .urgent)
        }
    }

    struct Hero: Equatable {
        let glyph: Glyph
        let title: String
        let detail: String
        let tone: StatusLine.Tone
    }
}
