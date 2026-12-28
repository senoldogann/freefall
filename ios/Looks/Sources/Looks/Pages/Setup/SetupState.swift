/// All that the page "Mac olmadan kur" shows, as a plain value.
public struct SetupState: Equatable, Sendable {
    /// Step 1: Freefall's own way into this phone ("Dışarıda da çalış").
    public enum Tunnel: Equatable, Sendable {
        /// Not switched on yet, or switched off.
        case off
        /// Starting, or waiting for iOS permission.
        case starting
        /// On, and the way into this phone is open.
        case on
        /// On after a restart without Wi-Fi: iOS opens no way on mobile data until airplane mode is switched on and off.
        case shutOut
        /// Could not be started, or stopped with a reason.
        case failed(String)
    }

    /// Step 3: Apple's image that lets this phone read and press its own screen.
    public enum ScreenImage: Equatable, Sendable {
        /// Not loaded yet, or removed by an iOS update.
        case notYet
        /// Being loaded right now.
        case loading
        /// Cannot be loaded on mobile data.
        case needsWiFi
        /// The phone must be unlocked for iOS to accept it.
        case needsUnlock
        /// Loading failed, with the reason.
        case failed(String)
        /// In place on this phone.
        case ready
    }

    /// The single next step for the owner, strictly in order 1 -> 2 -> 3 -> 4 -> ready.
    public enum NextStep: Equatable, Sendable {
        case turnOnTunnel
        case waitForTunnel
        case toggleAirplaneMode
        case pair
        case loadImage
        case waitForImage
        case connectWiFiForImage
        case unlockForImage
        case setUpKey
        case waitForKey
        case waitForInternetForKey
        case spendUnreadable
        case ready
    }

    public var tunnel: Tunnel
    public var pairing: PairingState
    public var image: ScreenImage
    public var ownKey: OwnKeyState

    public init(tunnel: Tunnel, pairing: PairingState, image: ScreenImage, ownKey: OwnKeyState) {
        self.tunnel = tunnel
        self.pairing = pairing
        self.image = image
        self.ownKey = ownKey
    }

    /// Whether all four steps are in place and working.
    public var isReady: Bool { nextStep == .ready }

    /// The single thing to do or wait for right now. A later step is never chosen while an earlier one is incomplete.
    public var nextStep: NextStep {
        switch tunnel {
        case .off, .failed: return .turnOnTunnel
        case .starting: return .waitForTunnel
        case .shutOut: return .toggleAirplaneMode
        case .on: break
        }
        if pairing != .done { return .pair }
        switch image {
        case .notYet, .failed: return .loadImage
        case .loading: return .waitForImage
        case .needsWiFi: return .connectWiFiForImage
        case .needsUnlock: return .unlockForImage
        case .ready: break
        }
        if ownKey.isBusy { return .waitForKey }
        if ownKey.trouble == .offline { return .waitForInternetForKey }
        if !ownKey.isWorking { return .setUpKey }
        if ownKey.usedToday == nil { return .spendUnreadable }
        return .ready
    }

    var isKeyReady: Bool { ownKey.isWorking && ownKey.usedToday != nil }

    var hero: Hero {
        switch nextStep {
        case .turnOnTunnel: tunnelHero
        case .waitForTunnel: Hero(glyph: .place, title: "Bağlantı açılıyor", detail: "iOS sorarsa “İzin Ver”i seç.", tone: .calm)
        case .toggleAirplaneMode: Hero(glyph: .exclamation, title: "Uçak modunu açıp kapat", detail: "Telefon yeniden başlayınca iOS mobil veride bağlantıyı açmıyor. Birkaç saniye açıp kapatınca açılır.", tone: .urgent)
        case .pair: pairingHero
        case .loadImage: imageHero
        case .waitForImage: Hero(glyph: .eye, title: "Ekran okuma yükleniyor", detail: "Wi-Fi açık, telefonun kilidi açık kalsın.", tone: .calm)
        case .connectWiFiForImage: Hero(glyph: .exclamation, title: "Wi-Fi gerekiyor", detail: "Ekran okuma dosyası yalnızca Wi-Fi'de yüklenir. Wi-Fi'ye bağlan, telefonun kilidi de açık olsun.", tone: .urgent)
        case .unlockForImage: Hero(glyph: .lock, title: "Telefonun kilidi açık olsun", detail: "Ekran okuma dosyasını iOS yalnızca kilit açıkken kabul ediyor.", tone: .urgent)
        case .setUpKey: keyHero
        case .waitForKey: Hero(glyph: .brain, title: "Anahtar kontrol ediliyor", detail: "Sağlayıcıdan yanıt bekleniyor.", tone: .calm)
        case .waitForInternetForKey: Hero(glyph: .exclamation, title: "İnternet yok", detail: ownKey.hasKey ? "İnternet gelince anahtarınla kendiliğinden çalışırım." : "İnternete bağlanınca anahtarını eklersin.", tone: .urgent)
        case .spendUnreadable: Hero(glyph: .exclamation, title: "Bugünkü tutar okunamıyor", detail: ownKey.usedWords, tone: .urgent)
        case .ready: Hero(glyph: .check, title: "Mac olmadan hazırım", detail: "Ekranı bu telefon kendisi okuyor ve dokunuyor, kendi anahtarınla düşünüyorum.", tone: .calm)
        }
    }

    /// The single button for the current step, or nil when waiting, done, or acting outside the app.
    var action: Action? {
        switch nextStep {
        case .turnOnTunnel: tunnelAction
        case .pair: pairingAction
        case .loadImage: imageAction
        case .setUpKey: keyAction
        case .waitForTunnel, .toggleAirplaneMode, .waitForImage, .connectWiFiForImage, .unlockForImage, .waitForKey, .waitForInternetForKey, .spendUnreadable, .ready:
            nil
        }
    }

    private var tunnelAction: Action {
        switch tunnel {
        case .failed: Action(title: "Yeniden aç", kind: .turnOnTunnel)
        case .off, .starting, .on, .shutOut: Action(title: "Dışarıda da çalış'ı aç", kind: .turnOnTunnel)
        }
    }

    private var pairingAction: Action {
        switch pairing {
        case .notYet: Action(title: "Eşleşmeye başla", kind: .openPairing)
        case .waiting: Action(title: "Eşleşme adımlarını gör", kind: .openPairing)
        case .failed(.noWiFi): Action(title: "Eşleşme sayfasını aç", kind: .openPairing)
        case .failed(.tooLate), .failed(.refused), .ended, .done: Action(title: "Yeniden eşleş", kind: .openPairing)
        }
    }

    private var imageAction: Action {
        switch image {
        case .failed: Action(title: "Yeniden dene", kind: .loadImage)
        case .notYet, .loading, .needsWiFi, .needsUnlock, .ready: Action(title: "Yükle", kind: .loadImage)
        }
    }

    private var keyAction: Action {
        if !ownKey.hasKey { return Action(title: "Anahtar ekle", kind: .openOwnKey) }
        return switch ownKey.trouble {
        case nil: Action(title: "Model seç", kind: .openOwnKey)
        case .refused: Action(title: "Anahtarı değiştir", kind: .openOwnKey)
        case .dayLimit: Action(title: "Sınırı değiştir", kind: .openOwnKey)
        case .noCredit, .offline, .other: Action(title: "Anahtar sayfasını aç", kind: .openOwnKey)
        }
    }

    /// Instructions shown only when iOS refuses to open the way after a restart on mobile data.
    var airplaneSteps: [String]? {
        guard nextStep == .toggleAirplaneMode else { return nil }
        return [
            "Uçak modunu aç.",
            "Birkaç saniye bekle, sonra kapat.",
            "Buraya dön, bağlantı açılır.",
        ]
    }

    /// All four steps in order, showing what is ready and what is still missing.
    var rows: [StepRow] {
        [
            StepRow(id: .tunnel, title: "Dışarıda da çalış", glyph: .place, value: tunnelValue, kind: tunnelRowKind),
            StepRow(id: .pairing, title: "Eşleşme", glyph: .key, value: pairingValue, kind: pairingRowKind),
            StepRow(id: .image, title: "Ekran okuma", glyph: .eye, value: imageValue, kind: imageRowKind),
            StepRow(id: .ownKey, title: "Kendi anahtarın", glyph: .brain, value: keyValue, kind: keyRowKind),
        ]
    }

    private var tunnelHero: Hero {
        switch tunnel {
        case let .failed(reason): Hero(glyph: .exclamation, title: "Bağlantı açılamadı", detail: reason, tone: .urgent)
        case .off, .starting, .on, .shutOut: Hero(glyph: .place, title: "Önce bağlantıyı aç", detail: "Ekranı bu telefonun içinden okuyup dokunmam için “Dışarıda da çalış” açık olmalı. iOS bir kez izin sorar.", tone: .calm)
        }
    }

    private var pairingHero: Hero {
        switch pairing {
        case .notYet: Hero(glyph: .phone, title: "Bu telefonla eşleş", detail: "Ekranı okuyup dokunmam için iOS onayını istiyor. Bir dakika sürer, en çok on dakika.", tone: .calm)
        case let .waiting(name): Hero(glyph: .phone, title: "Seni Ayarlar'da bekliyorum", detail: "Bir dakika sürer, on dakikan var. Ayarlar'da “Pair with \(name)” satırına dokun.", tone: .calm)
        case .failed(.tooLate): Hero(glyph: .exclamation, title: "On dakika doldu", detail: "Hazır olduğunda eşleşmeyi yeniden başlat.", tone: .urgent)
        case .failed(.noWiFi): Hero(glyph: .exclamation, title: "Wi-Fi gerekiyor", detail: "iOS yalnızca Wi-Fi'de eşleştiriyor. Bağlanınca eşleşmeyi yeniden başlat.", tone: .urgent)
        case .failed(.refused): Hero(glyph: .exclamation, title: "Eşleşme tutmadı", detail: "iOS beni içeri almadı. Bir kez daha deneyelim.", tone: .urgent)
        case .ended, .done: Hero(glyph: .exclamation, title: "Eşleşmemiz silinmiş", detail: "Parolan değişince ya da iPhone güncellenince iOS bunu yapabiliyor. Yeniden eşleşelim.", tone: .urgent)
        }
    }

    private var imageHero: Hero {
        switch image {
        case let .failed(reason): Hero(glyph: .exclamation, title: "Ekran okuma yüklenemedi", detail: reason, tone: .urgent)
        case .notYet, .loading, .needsWiFi, .needsUnlock, .ready:
            Hero(glyph: .eye, title: "Ekran okuma dosyasını yükle", detail: "Apple'dan bir kez yüklenir, iOS güncellenince yenilenir. Wi-Fi ve açık kilit gerekir.", tone: .calm)
        }
    }

    private var keyHero: Hero {
        if !ownKey.hasKey {
            if let trouble = ownKey.troubleWords {
                return Hero(glyph: .exclamation, title: ownKey.standing, detail: trouble, tone: .urgent)
            }
            return Hero(glyph: .key, title: "Kendi anahtarını ekle", detail: "Mac olmadan düşünebilmem için kendi anahtarın gerekiyor. Kullandıkça kendi hesabından ödersin.", tone: .calm)
        }
        return switch ownKey.trouble {
        case nil: Hero(glyph: .brain, title: "Bir model seç", detail: "Anahtarın var, düşünecek modeli seçmen kaldı.", tone: .calm)
        case .refused: Hero(glyph: .exclamation, title: "Anahtar kabul edilmedi", detail: ownKey.troubleWords ?? "\(ownKey.house.company) bu anahtarı kabul etmedi. Anahtarı silip yenisini yaz.", tone: .urgent)
        case .noCredit: Hero(glyph: .exclamation, title: "Hesapta para kalmadı", detail: "\(ownKey.house.company) hesabına para yükle ya da başka bir anahtar seç.", tone: .urgent)
        case .dayLimit: Hero(glyph: .exclamation, title: "Bugünkü sınır doldu", detail: "Düşünme isteyen işler yarına kalır. İstersen günlük sınırı büyütebilirsin.", tone: .urgent)
        case .offline: Hero(glyph: .exclamation, title: "İnternet yok", detail: "İnternet gelince anahtarınla kendiliğinden çalışırım.", tone: .urgent)
        case let .other(words): Hero(glyph: .exclamation, title: "Şu an düşünemiyorum", detail: words, tone: .urgent)
        }
    }

    private var tunnelValue: String {
        switch tunnel {
        case .off: "Kapalı"
        case .starting: "Açılıyor"
        case .on: "Açık"
        case .shutOut: "Uçak modu"
        case .failed: "Açılamadı"
        }
    }

    private var tunnelRowKind: RowKind {
        switch tunnel {
        case .on: .done
        case .starting: .waiting
        case .off, .shutOut, .failed: .pending
        }
    }

    private var pairingValue: String {
        switch pairing {
        case .notYet: "Yapılmadı"
        case .waiting: "Bekliyor"
        case .done: "Eşleştik"
        case .failed(.tooLate): "Süre doldu"
        case .failed(.noWiFi): "Wi-Fi gerek"
        case .failed(.refused): "Tutmadı"
        case .ended: "Silinmiş"
        }
    }

    private var pairingRowKind: RowKind {
        if pairing == .done { return .done }
        if case .waiting = pairing, nextStep == .pair { return .waiting }
        return .pending
    }

    private var imageValue: String {
        switch image {
        case .notYet: "Yüklenmedi"
        case .loading: "Yükleniyor"
        case .needsWiFi: "Wi-Fi gerek"
        case .needsUnlock: "Kilit açık olmalı"
        case .failed: "Yüklenemedi"
        case .ready: "Hazır"
        }
    }

    private var imageRowKind: RowKind {
        if image == .ready { return .done }
        if nextStep == .waitForImage { return .waiting }
        return .pending
    }

    private var keyValue: String {
        if isKeyReady { return ownKey.model?.name ?? ownKey.house.name }
        if ownKey.isBusy { return "Kontrol ediliyor" }
        return switch ownKey.trouble {
        case nil: !ownKey.hasKey ? "Yok" : ownKey.model == nil ? "Model seç" : "Tutar okunamıyor"
        case .refused: "Kabul edilmedi"
        case .noCredit: "Para kalmadı"
        case .dayLimit: "Sınır doldu"
        case .offline: "İnternet yok"
        case .other: "Çalışmıyor"
        }
    }

    private var keyRowKind: RowKind {
        if isKeyReady { return .done }
        if nextStep == .waitForKey { return .waiting }
        return .pending
    }

    struct Hero: Equatable {
        let glyph: Glyph
        let title: String
        let detail: String
        let tone: StatusLine.Tone
    }

    struct Action: Equatable {
        let title: String
        let kind: ActionKind
    }

    enum ActionKind: Equatable { case turnOnTunnel, openPairing, loadImage, openOwnKey }

    enum RowID: Equatable, Hashable { case tunnel, pairing, image, ownKey }

    enum RowKind: Equatable { case done, waiting, pending }

    struct StepRow: Equatable, Identifiable {
        let id: RowID
        let title: String
        let glyph: Glyph
        let value: String
        let kind: RowKind
    }
}

/// What the owner can do on the page "Mac olmadan kur".
@MainActor
public struct SetupActions {
    /// Switches on "Dışarıda da çalış" (and lets iOS ask for permission the first time).
    let turnOnTunnel: () -> Void
    /// Leads to the pairing page.
    let openPairing: () -> Void
    /// Starts loading Apple's image for reading the screen.
    let loadImage: () -> Void
    /// Leads to the own-key page.
    let openOwnKey: () -> Void

    public init(turnOnTunnel: @escaping () -> Void, openPairing: @escaping () -> Void, loadImage: @escaping () -> Void, openOwnKey: @escaping () -> Void) {
        self.turnOnTunnel = turnOnTunnel
        self.openPairing = openPairing
        self.loadImage = loadImage
        self.openOwnKey = openOwnKey
    }

    /// For a picture, which nobody can press.
    public static let none = SetupActions(turnOnTunnel: {}, openPairing: {}, loadImage: {}, openOwnKey: {})
}
