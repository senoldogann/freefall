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

    /// Why the tunnel is off.
    public enum OffReason: Equatable, Sendable {
        case hisChoice
        /// iOS runs one VPN at a time and switched ours off for another one.
        case otherVPN
        /// It is wanted, and iOS does not run it.
        case stopped
    }

    public var power: Power
    /// Only looked at while it is off.
    public var offBecause: OffReason
    public var door: Door
    public var network: Network
    public var isMacThere: Bool
    /// Whether Tailscale's app brings this phone and the Mac together at the moment.
    public var hasOtherNetwork: Bool
    /// What went wrong with the last thing the owner did here.
    public var problem: String?

    public init(power: Power, offBecause: OffReason, door: Door, network: Network, isMacThere: Bool, hasOtherNetwork: Bool, problem: String?) {
        self.power = power
        self.offBecause = offBecause
        self.door = door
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
        case .waitingForMac: "Telefonun kapısı Mac'i bekliyor"
        }
    }

    var hero: Hero {
        switch power {
        case .off: off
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

    private var off: Hero {
        let now = hasOtherNetwork ? "Şimdi Tailscale uygulamasıyla ulaşıyorum. Dışarıda koparsa Wi-Fi beklerim." : "Şimdi yalnızca Mac'inle aynı Wi-Fi'de çalışırım."
        return switch offBecause {
        case .hisChoice: Hero(glyph: .place, title: "Dışarıda çalışma kapalı", detail: now, tone: .calm)
        case .otherVPN: Hero(glyph: .exclamation, title: "Yerimi başka bir VPN aldı", detail: "iOS aynı anda tek VPN çalıştırıyor. \(now)", tone: .urgent)
        case .stopped: Hero(glyph: .exclamation, title: "Dışarıda çalışma durdu", detail: "iOS tünelimi çalıştırmıyor, yeniden aç. \(now)", tone: .urgent)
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
