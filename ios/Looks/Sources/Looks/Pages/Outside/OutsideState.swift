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

    /// Whether the owner wants no Mac at all.
    public enum Alone: Equatable, Sendable {
        case off, on
        /// It is on, and what is missing for it.
        case incomplete(String)
        /// It is wanted, and the Mac has not left the phone yet, or not heard of it.
        case beginning(String)
        /// It is on, and why it cannot be switched off now.
        case kept(String)
        /// Why it cannot be switched on now.
        case impossible(String)
    }

    /// Why the tunnel is off.
    public enum OffReason: Equatable, Sendable {
        case hisChoice
        /// iOS runs one VPN at a time and switched ours off for another one.
        case otherVPN
        /// It is wanted, and iOS does not run it.
        case stopped
        /// This build of the app has no tunnel, so nothing leads to this page.
        case notInThisApp
    }

    public var power: Power
    /// Only looked at while it is off.
    public var offBecause: OffReason
    public var door: Door
    /// Whether the phone has paired with itself, so that no Mac is needed for the way in.
    public var isPairedWithItself: Bool
    public var network: Network
    public var isMacThere: Bool
    /// Whether Tailscale's app brings this phone and the Mac together at the moment.
    public var hasOtherNetwork: Bool
    public var alone: Alone
    /// Who thinks without the Mac. Nil if nobody can.
    public var mind: String?
    /// What went wrong with the last thing the owner did here.
    public var problem: String?

    public init(power: Power, offBecause: OffReason, door: Door, isPairedWithItself: Bool, network: Network, isMacThere: Bool, hasOtherNetwork: Bool, alone: Alone, mind: String?, problem: String?) {
        self.power = power
        self.offBecause = offBecause
        self.door = door
        self.isPairedWithItself = isPairedWithItself
        self.network = network
        self.isMacThere = isMacThere
        self.hasOtherNetwork = hasOtherNetwork
        self.alone = alone
        self.mind = mind
        self.problem = problem
    }

    /// What is wrong with the three things that are needed, in the order in which they help. What to do about it is told in their
    /// rows.
    var missing: [String] { (isAlone ? [missingMind, missingDoor] : [missingNetwork, isMacThere ? nil : localized("Mac'ine bağlı değilim"), missingDoor]).compactMap(\.self) }

    /// The private network leads to the Mac, so whoever wants none can do without it.
    var isAlone: Bool {
        switch alone {
        case .on, .incomplete, .beginning, .kept: true
        case .off, .impossible: false
        }
    }

    /// Whether it works on mobile data as well, as soon as the Mac is there if one is wanted.
    var isReady: Bool { power == .on && door == .open && (isAlone ? mind != nil : network == .joined) }

    /// Whether it cannot become ready by itself. A Mac that is away for a while is another matter.
    var isWaitingForOwner: Bool { (isAlone ? missingMind : missingNetwork) != nil || missingDoor != nil }

    var canChangeAlone: Bool {
        switch alone {
        case .on, .incomplete, .beginning, .off: true
        case .kept, .impossible: false
        }
    }

    /// What stands under the switch "Mac olmadan çalış".
    var aloneNote: String? {
        switch alone {
        case .off, .on: nil
        case let .incomplete(why), let .beginning(why), let .kept(why), let .impossible(why): why
        }
    }

    private var missingNetwork: String? {
        switch network {
        case .joined, .loginComing: nil
        case .loginNeeded: localized("Tailscale ağına giriş yapılmadı")
        case .failed: localized("Tailscale ağına giremedim")
        }
    }

    private var missingMind: String? { mind == nil ? localized("Düşünmem için anahtar yok") : nil }

    private var missingDoor: String? {
        switch door {
        case .open, .opening: nil
        case .failed: localized("Telefonun bağlantısı tamamlanmadı")
        case .shutOut: localized("Telefonun kapısı kapalı")
        case .notPaired: localized("Telefonla eşleşmedim")
        }
    }

    var hero: Hero {
        switch power {
        case .off where isAlone && offBecause == .hisChoice: Hero(glyph: .exclamation, title: localized("Ekrana ulaşamıyorum"), detail: localized("Mac olmadan çalışmam için “Dışarıda da çalış” açık olmalı."), tone: .urgent)
        case .off: off
        case .turningOn: Hero(glyph: .place, title: localized("Açılıyor"), detail: localized("iOS sorarsa “İzin Ver”i seç."), tone: .calm)
        case .turningOff: Hero(glyph: .place, title: localized("Kapanıyor"), detail: localized("Birkaç saniye sürebilir."), tone: .calm)
        case .on:
            if !missing.isEmpty {
                Hero(glyph: .exclamation, title: localized("\(missing.count) eksik var"), detail: missing.joined(separator: "\n"), tone: .urgent)
            } else if door == .opening || (!isAlone && network == .loginComing) {
                Hero(glyph: .place, title: localized("Hazırlanıyor"), detail: localized("Birkaç saniye sürebilir."), tone: .calm)
            } else if isAlone {
                Hero(glyph: .phone, title: localized("Mac olmadan çalışıyorum"), detail: localized("Ekranı bu telefon kendisi okuyor ve dokunuyor."), tone: .calm)
            } else {
                Hero(glyph: .place, title: localized("Dışarıda da hazırım"), detail: localized("Wi-Fi olmadan da ekranı okur ve dokunurum."), tone: .calm)
            }
        }
    }

    private var off: Hero {
        let now = isAlone ? localized("Açılana kadar ekrana ulaşamıyorum.") : hasOtherNetwork ? localized("Şimdi Tailscale uygulamasıyla ulaşıyorum. Dışarıda koparsa Wi-Fi beklerim.") : localized("Şimdi yalnızca Mac'inle aynı Wi-Fi'de çalışırım.")
        return switch offBecause {
        case .hisChoice, .notInThisApp: Hero(glyph: .place, title: localized("Dışarıda çalışma kapalı"), detail: now, tone: .calm)
        case .otherVPN: Hero(glyph: .exclamation, title: localized("Yerimi başka bir VPN aldı"), detail: localized("iOS aynı anda tek VPN çalıştırıyor. \(now)"), tone: .urgent)
        case .stopped: Hero(glyph: .exclamation, title: localized("Dışarıda çalışma durdu"), detail: localized("iOS tünelimi çalıştırmıyor, yeniden aç. \(now)"), tone: .urgent)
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
