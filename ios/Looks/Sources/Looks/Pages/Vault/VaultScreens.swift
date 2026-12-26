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
                    PageText("Girişlerin, kartların ve kimlik bilgilerin burada. Açmak için telefona bak.", \.body).foregroundStyle(.soft)
                }
                .multilineTextAlignment(.center)
                .padding(.horizontal, 28)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, 96)
            .padding(.bottom, 40)
            MainButton("Yüzümle aç") {}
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
                PageGroup { ButtonRow(RowLabel("\(free.count) giriş planlarda sormaz").wrong(free.map(\.name).formatted(.list(type: .and))).action("Hep sor")) {} }
            }
            VaultSearch()
            VStack(alignment: .leading, spacing: 8) {
                PageText("Kartlar", \.label).foregroundStyle(.soft).padding(.horizontal, PageMetrics.inset)
                let row = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
                row { ForEach(state.cards) { VaultCardFace(entry: $0, isFirst: $0.id == state.cards.first?.id) } }
            }
            PageGroup("Girişler", note: "Ödemeden önce her durumda sorar.") {
                ForEach(state.logins) { VaultRow(entry: $0) }
                LinkRow(RowLabel("Tüm girişler").value("\(state.logins.count + state.otherLogins)"), to: "all")
            }
            PageGroup("Kilitli bilgiler") { ForEach(state.locked) { VaultRow(entry: $0) } }
            PageGroup("Kilitsiz bilgiler", note: "Claude bunları bilir ve işlerinde kullanır.") { ForEach(state.known) { VaultRow(entry: $0) } }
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
                ButtonRow("Yüzümle göster") {}
            }
            PageGroup("Ne zaman sorar") {
                ChoiceRow(RowLabel(VaultStep.face.title).detail("Her işte bir kez, yüzünle."), isChosen: entry.step == .face) {}
                // choosing it leads to `VaultFreedomScreen`
                ChoiceRow(RowLabel(VaultStep.planned.title).wrong("Yüzünle onayladığın planda kendi girer. Mac'ini ele geçiren biri de bu girişi kullanabilir."), isChosen: entry.step == .planned) {}
            }
            PageGroup("Kim ne görür") {
                ValueRow(RowLabel("Sen").sign(.person).value("Hepsini"))
                ValueRow(RowLabel("Claude ve Mac").sign(.brain).value("Yalnız adını"))
                ValueRow(RowLabel("Girdiğin site").sign(.globe).value("Kullanıcı adını ve parolayı"))
            }
            PageGroup("Nereye yazılır", note: "Başka bir adreste önce sana sorar.") {
                ForEach(places, id: \.host) { place in ValueRow(RowLabel(place.host.breakingAtDots).detail(place.since)) }
                ButtonRow("Yer ekle") {}
            }
            PageGroup {
                LinkRow(RowLabel("Son kullanım").sign(.clock).value(lastUse), to: "history")
                DangerRow("Girişi sil") {}
            }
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
            PageGroup("Arkadaki güvenlik kodu", note: "Kilitli saklanır. İstemezsen boş bırak, ödemede sorar. Kartının şifresini buraya yazma.") {
                SecretRow("Üç rakam", text: .constant(""))
            }
            PageGroup { StatusLine(.card, "Ödemede önce Apple Pay ve Cüzdan denenir. Bu kart ikisi de yoksa kullanılır.", tone: .calm) }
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
                HeroRow(.vault, title: "Kilitli olanı Claude görmez", detail: "Girişler, kartlar, kimlik numarası ve IBAN bu telefonda kilitli durur. Claude yalnız adlarını bilir.", tone: .calm)
                StatusLine(.unlock, "Adres, telefon, plaka ve bedenler kilitsizdir. Claude bunları bilir ve işlerinde kullanır.", tone: .calm)
            }
            PageGroup("Girişlerini getir", note: "Yalnız Freefall'un kullanacağı girişleri seç. Asılları Parolalar'da kalır.") {
                OpeningRow(RowLabel("Parolalar'dan aktar").sign(.key), isOpen: true, toggle: {}) {
                    StepList([
                        "Parolalar'da “Verileri Başka Bir Uygulamaya Aktar”a dokun.",
                        "Girişleri seç, yüzünle onayla.",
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
                LinkRow(RowLabel("Adres, telefon, plaka").sign(.house).detail("Kilitsiz, Claude bilir"), to: "known")
            }
        }
    }
}
