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
        /// Neither has the phone paired with itself nor has a Mac told what to go in with.
        case notPaired
    }

    /// The owner's private network, which the tunnel joins in place of Tailscale's app.
    public enum Network: Equatable, Sendable {
        case joined, loginNeeded
        /// The page to sign in on is on its way.
        case loginComing
        /// Why it cannot be joined.
        case failed(String)
    }

    public var power: Power
    public var door: Door
    /// Whether the phone has paired with itself, so that no Mac is needed for the way in.
    public var isPairedWithItself: Bool
    public var network: Network
    public var isMacThere: Bool
    /// Whether Tailscale's app brings this phone and the Mac together at the moment.
    public var hasOtherNetwork: Bool
    /// What went wrong with the last thing the owner did here.
    public var problem: String?

    public init(power: Power, door: Door, isPairedWithItself: Bool, network: Network, isMacThere: Bool, hasOtherNetwork: Bool, problem: String?) {
        self.power = power
        self.door = door
        self.isPairedWithItself = isPairedWithItself
        self.network = network
        self.isMacThere = isMacThere
        self.hasOtherNetwork = hasOtherNetwork
        self.problem = problem
    }

    /// What is wrong with the three things that are needed, in the order in which they help. What to do about it is told in their
    /// rows.
    var missing: [String] { [missingNetwork, isMacThere ? nil : "Mac'ine bağlı değilim", missingDoor].compactMap(\.self) }

    /// Whether it works on mobile data as well, as soon as the Mac is there.
    var isReady: Bool { power == .on && door == .open && network == .joined }

    /// Whether it cannot become ready by itself. A Mac that is away for a while is another matter.
    var isWaitingForOwner: Bool { missingNetwork != nil || missingDoor != nil }

    private var missingNetwork: String? {
        switch network {
        case .joined, .loginComing: nil
        case .loginNeeded: "Tailscale ağına giriş yapılmadı"
        case .failed: "Tailscale ağına giremedim"
        }
    }

    private var missingDoor: String? {
        switch door {
        case .open, .opening: nil
        case .failed: "Telefonun bağlantısı tamamlanmadı"
        case .shutOut: "Telefonun kapısı kapalı"
        case .notPaired: "Telefonla eşleşmedim"
        }
    }

    var hero: Hero {
        switch power {
        case .off: Hero(glyph: .place, title: "Dışarıda çalışma kapalı", detail: hasOtherNetwork ? "Şimdi Tailscale uygulamasıyla ulaşıyorum. Dışarıda koparsa Wi-Fi beklerim." : "Şimdi yalnızca Mac'inle aynı Wi-Fi'de çalışırım.", tone: .calm)
        case .turningOn: Hero(glyph: .place, title: "Açılıyor", detail: "iOS sorarsa “İzin Ver”i seç.", tone: .calm)
        case .turningOff: Hero(glyph: .place, title: "Kapanıyor", detail: "Birkaç saniye sürebilir.", tone: .calm)
        case .on:
            if !missing.isEmpty {
                Hero(glyph: .exclamation, title: "\(missing.count) eksik var", detail: missing.joined(separator: "\n"), tone: .urgent)
            } else if door == .opening || network == .loginComing {
                Hero(glyph: .place, title: "Hazırlanıyor", detail: "Birkaç saniye sürebilir.", tone: .calm)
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

    public init(turnOn: @escaping () -> Void, turnOff: @escaping () -> Void, logIn: @escaping () -> Void) {
        self.turnOn = turnOn
        self.turnOff = turnOff
        self.logIn = logIn
    }

    /// For a picture, which nobody can press.
    public static let none = OutsideActions(turnOn: {}, turnOff: {}, logIn: {})
}
