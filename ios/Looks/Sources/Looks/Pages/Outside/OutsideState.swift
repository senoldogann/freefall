/// All that the page "Dışarıda" shows, as a plain value.
public struct OutsideState: Equatable, Sendable {
    /// Freefall's own tunnel. Starting it takes seconds, and iOS may ask in between.
    public enum Power: Equatable, Sendable { case off, turningOn, on, turningOff }

    /// The way into this phone from within.
    public enum Door: Equatable, Sendable {
        case open, opening
        case failed(String)
        /// Mobile data is the only network, where iOS opens no new way.
        case shutOut
        /// The Mac has not told yet what to go in with.
        case waitingForMac
    }

    /// The owner's private network, which the tunnel joins in place of Tailscale's app.
    public enum Network: Equatable, Sendable {
        case joined, loginNeeded
        /// The page to sign in on is on its way.
        case loginComing
        /// Why it cannot be joined.
        case failed(String)
    }

    /// Whether the owner wants no Mac at all.
    public enum Alone: Equatable, Sendable {
        case off, on
        /// It is wanted, and the Mac has not left the phone yet, or not heard of it.
        case beginning(String)
        /// It is on, and why it cannot be switched off now.
        case kept(String)
        /// Why it cannot be switched on now.
        case impossible(String)
    }

    public var power: Power
    public var door: Door
    public var network: Network
    public var isMacThere: Bool
    /// Whether Tailscale's app brings this phone and the Mac together at the moment.
    public var hasOtherNetwork: Bool
    public var alone: Alone
    /// Who thinks without the Mac. Nil if nobody can.
    public var mind: String?
    /// What went wrong with the last thing the owner did here.
    public var problem: String?

    public init(power: Power, door: Door, network: Network, isMacThere: Bool, hasOtherNetwork: Bool, alone: Alone, mind: String?, problem: String?) {
        self.power = power
        self.door = door
        self.network = network
        self.isMacThere = isMacThere
        self.hasOtherNetwork = hasOtherNetwork
        self.alone = alone
        self.mind = mind
        self.problem = problem
    }

    /// What is wrong with the three things that are needed, in the order in which they help. What to do about it is told in their
    /// rows.
    var missing: [String] { (isAlone ? [missingMind, missingDoor] : [missingNetwork, isMacThere ? nil : "Mac'ine bağlı değilim", missingDoor]).compactMap(\.self) }

    /// The private network leads to the Mac, so whoever wants none can do without it.
    var isAlone: Bool {
        switch alone {
        case .on, .beginning, .kept: true
        case .off, .impossible: false
        }
    }

    /// Whether it works on mobile data as well, as soon as the Mac is there if one is wanted.
    var isReady: Bool { power == .on && door == .open && (isAlone ? mind != nil : network == .joined) }

    /// Whether it cannot become ready by itself. A Mac that is away for a while is another matter.
    var isWaitingForOwner: Bool { (isAlone ? missingMind : missingNetwork) != nil || missingDoor != nil }

    var canChangeAlone: Bool {
        switch alone {
        case .on, .beginning, .off: true
        case .kept, .impossible: false
        }
    }

    /// What stands under the switch "Mac olmadan çalış".
    var aloneNote: String? {
        switch alone {
        case .off, .on: nil
        case let .beginning(why), let .kept(why), let .impossible(why): why
        }
    }

    private var missingNetwork: String? {
        switch network {
        case .joined, .loginComing: nil
        case .loginNeeded: "Tailscale ağına giriş yapılmadı"
        case .failed: "Tailscale ağına giremedim"
        }
    }

    private var missingMind: String? { mind == nil ? "Düşünmem için anahtar yok" : nil }

    private var missingDoor: String? {
        switch door {
        case .open, .opening: nil
        case .failed: "Telefonun bağlantısı tamamlanmadı"
        case .shutOut: "Telefonun kapısı kapalı"
        case .waitingForMac: "Telefonun kapısı Mac'i bekliyor"
        }
    }

    var hero: Hero {
        switch power {
        case .off where isAlone: Hero(glyph: .exclamation, title: "Ekrana ulaşamıyorum", detail: "Mac olmadan çalışmam için “Dışarıda da çalış” açık olmalı.", tone: .urgent)
        case .off: Hero(glyph: .place, title: "Dışarıda çalışma kapalı", detail: hasOtherNetwork ? "Şimdi Tailscale uygulamasıyla ulaşıyorum. Dışarıda koparsa Wi-Fi beklerim." : "Şimdi yalnızca Mac'inle aynı Wi-Fi'de çalışırım.", tone: .calm)
        case .turningOn: Hero(glyph: .place, title: "Açılıyor", detail: "iOS sorarsa “İzin Ver”i seç.", tone: .calm)
        case .turningOff: Hero(glyph: .place, title: "Kapanıyor", detail: "Birkaç saniye sürebilir.", tone: .calm)
        case .on:
            if !missing.isEmpty {
                Hero(glyph: .exclamation, title: "\(missing.count) eksik var", detail: missing.joined(separator: "\n"), tone: .urgent)
            } else if door == .opening || (!isAlone && network == .loginComing) {
                Hero(glyph: .place, title: "Hazırlanıyor", detail: "Birkaç saniye sürebilir.", tone: .calm)
            } else if isAlone {
                Hero(glyph: .phone, title: "Mac olmadan çalışıyorum", detail: "Ekranı bu telefon kendisi okuyor ve dokunuyor.", tone: .calm)
            } else {
                Hero(glyph: .place, title: "Dışarıda da hazırım", detail: "Wi-Fi olmadan da ekranı okur ve dokunurum.", tone: .calm)
            }
        }
    }

    struct Hero: Equatable {
        let glyph: Glyph
        let title: String
        let detail: String
        let tone: StatusLine.Tone
    }
}

/// What the owner can do on the page "Dışarıda".
@MainActor
public struct OutsideActions {
    let turnOn: () -> Void
    let turnOff: () -> Void
    /// Opens the page on which he lets this phone into his private network.
    let logIn: () -> Void
    /// Sends the Mac away, or has it back.
    let workAlone: (Bool) -> Void

    public init(turnOn: @escaping () -> Void, turnOff: @escaping () -> Void, logIn: @escaping () -> Void, workAlone: @escaping (Bool) -> Void) {
        self.turnOn = turnOn
        self.turnOff = turnOff
        self.logIn = logIn
        self.workAlone = workAlone
    }

    /// For a picture, which nobody can press.
    public static let none = OutsideActions(turnOn: {}, turnOff: {}, logIn: {}, workAlone: { _ in })
}
