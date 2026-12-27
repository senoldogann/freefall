import SwiftUI

/// The vault before his face was seen. It tells neither names nor how many there are.
public struct VaultLockedScreen: View {
    @Environment(\.look) private var look

    public init() {}

    public var body: some View {
        PageScreen("Kasa") {
            VStack(spacing: 22) {
                Sign(.vault)
                    .typeset(\.number)
                    .dynamicTypeSize(.accessibility2)
                    .foregroundStyle(.signalText)
                    .frame(width: 124, height: 124)
                    .background(.card, in: look.corners[\.card])
                    .overlay { look.corners[\.card].strokeBorder(.line, lineWidth: 1) }
                VStack(spacing: 6) {
                    PageText("Kilitli", \.question)
                    PageText("Girişlerin, kartların ve kimlik bilgilerin burada. Yalnız sen açabilirsin.", \.body).foregroundStyle(.soft)
                }
                .multilineTextAlignment(.center)
                .padding(.horizontal, 28)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, 96)
            .padding(.bottom, 40)
            MainButton("Face ID ile aç") {}
        }
    }
}

/// Everything that is kept, by what it is.
public struct VaultScreen: View {
    private let state: VaultState
    @Environment(\.dynamicTypeSize) private var textSize

    public init(state: VaultState) { self.state = state }

    public var body: some View {
        PageScreen("Kasa") {
            let free = state.logins.filter { $0.step == .planned }
            if !free.isEmpty {
                PageGroup { ButtonRow(RowLabel("\(free.count) giriş için planlı işte sormam").wrong(free.map(\.name).formatted(.list(type: .and))).action("Hep sor")) {} }
            }
            VaultSearch()
            VStack(alignment: .leading, spacing: 8) {
                PageText("Kartlar", \.label).foregroundStyle(.soft).padding(.horizontal, PageMetrics.inset)
                let row = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
                row { ForEach(state.cards) { VaultCardFace(entry: $0) } }
            }
            PageGroup("Girişler", note: "Girmeden önce hep sorarım; sormamamı seçtiklerin işaretli.") {
                ForEach(state.logins) { VaultRow(entry: $0) }
                LinkRow(RowLabel("Tüm girişler").value("\(state.logins.count + state.otherLogins)"), to: "all")
            }
            PageGroup("Claude'un görmedikleri", note: "Yazmadan önce hep sorarım.") { ForEach(state.locked) { VaultRow(entry: $0) } }
            PageGroup("Claude'un bildikleri", note: "İşlerinde sormadan kullanırım.") { ForEach(state.known) { VaultRow(entry: $0) } }
            PageGroup { LinkRow(RowLabel("Son kullanım").sign(.clock).value(state.lastUse), to: "history") }
        }
    }
}

/// One login: who gets it, when he is asked, and where it may go.
public struct VaultEntryScreen: View {
    private let entry: VaultEntry
    /// Each with the day on which he allowed it.
    private let places: [(host: String, since: String)]
    private let lastUse: String

    public init(entry: VaultEntry, places: [(host: String, since: String)], lastUse: String) {
        self.entry = entry
        self.places = places
        self.lastUse = lastUse
    }

    public var body: some View {
        PageScreen(entry.name) {
            PageGroup {
                ValueRow(RowLabel("Kullanıcı adı").value("Gizli"))
                ValueRow(RowLabel("Parola").value("Gizli"))
                ButtonRow("Face ID ile göster") {}
            }
            PageGroup("Ne zaman sorayım?") {
                ChoiceRow(RowLabel(VaultStep.face.title).detail("Her işte bir kez, Face ID ile."), isChosen: entry.step == .face) {}
                // choosing it leads to `VaultFreedomScreen`
                ChoiceRow(RowLabel(VaultStep.planned.title).wrong("Face ID ile onayladığın planlı işlerde sormadan girerim. Mac'ini ele geçiren biri de girebilir."), isChosen: entry.step == .planned) {}
            }
            PageGroup("Kim ne görür") {
                ValueRow(RowLabel("Sen").sign(.person).value("Hepsi"))
                ValueRow(RowLabel("Claude ve Mac").sign(.brain).value("Yalnız adı"))
                ValueRow(RowLabel("Girdiğin site").sign(.globe).value("Kullanıcı adı ve parola"))
            }
            PageGroup("Nereye yazılır", note: "Başka bir adreste önce sana sorarım.") {
                ForEach(places, id: \.host) { place in ValueRow(RowLabel(place.host.breakingAtDots).detail(place.since)) }
                ButtonRow("Site ekle") {}
            }
            PageGroup { LinkRow(RowLabel("Son kullanım").sign(.clock).value(lastUse), to: "history") }
            // by itself, as on the other pages: a tap a little too low must not delete
            PageGroup { DangerRow("Girişi sil") {} }
        }
    }
}

/// Adding a card: the camera reads the front, he writes the code from the back.
public struct VaultCardScreen: View {
    public init() {}

    public var body: some View {
        PageScreen("Kart ekle") {
            VaultFinder()
            // the whole number, only here: with dots he could not see a digit that was read wrong
            PageGroup("Kartınla karşılaştır", note: "Fotoğraf saklanmaz. Numarayı Claude ve Mac görmez; yalnız onayladığın ödemede siteye yazılır.") {
                VaultFieldRow(name: "Numara", value: "0000 1234 5678 9010")
                VaultFieldRow(name: "Son kullanma", value: "09/30")
                VaultFieldRow(name: "Üzerindeki ad", value: "DENİZ ÖRNEK")
                VaultFieldRow(name: "Kartın adı", value: "Ana kart")
            }
            PageGroup("Arkadaki güvenlik kodu", note: "Kilitli saklanır. İstersen boş bırak; öderken sana sorarım. Kartının şifresini buraya yazma.") {
                SecretRow("Üç rakam", text: .constant(""))
            }
            PageGroup { StatusLine(.card, "Öderken önce Apple Pay'i ve Cüzdan'ı denerim. İkisi de olmazsa bu kartı kullanırım.", tone: .calm) }
            MainButton("Kasaya ekle") {}
        }
    }
}

/// The empty vault: what can be brought along, and what is written by hand.
public struct VaultStartScreen: View {
    @Environment(\.dynamicTypeSize) private var textSize

    public init() {}

    public var body: some View {
        PageScreen("Kasanı doldur") {
            PageGroup {
                HeroRow(.vault, title: "Şifreni ve kartını Claude görmez", detail: "Bu telefonda kilitli dururlar. Claude yalnız adlarını bilir.", tone: .calm)
                StatusLine(.unlock, "Adresini, telefonunu, plakanı ve bedenlerini Claude da bilir; işlerinde kullanırım.", tone: .calm)
            }
            PageGroup("Girişlerini getir", note: "Yalnız Freefall'un kullanacağı girişleri seç. Asılları Parolalar'da kalır.") {
                OpeningRow(RowLabel("Parolalar'dan aktar").sign(.key), isOpen: true, toggle: {}) {
                    StepList([
                        "Parolalar'da “Verileri Başka Bir Uygulamaya Aktar”a dokun.",
                        "Girişleri seç, Face ID ile onayla.",
                        "Listeden Freefall'u seç.",
                    ])
                    StepNote("Freefall listede yoksa girişi elle yaz.")
                    // under the words of the steps
                    ButtonRow("Parolalar'ı aç") {}.padding(.leading, textSize.isAccessibilitySize ? 0 : PageMetrics.signWidth(at: textSize) + PageMetrics.gap)
                }
                OpeningRow(RowLabel("1Password'den aktar").sign(.key), isOpen: false, toggle: {}) { EmptyView() }
            }
            PageGroup("Kendin ekle", note: "Cüzdan'daki kartların taşınmaz. Ödemede oradan doldurulur.") {
                LinkRow(RowLabel("Kart tara").sign(.camera), to: "card")
                LinkRow(RowLabel("Giriş yaz").sign(.keyboard), to: "login")
                LinkRow(RowLabel("Adres, telefon, plaka").sign(.house).detail("Bunları Claude da bilir"), to: "known")
            }
        }
    }
}
