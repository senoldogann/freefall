import SwiftUI

/// The vault before his face was seen. It tells neither names nor how many there are.
public struct VaultLockedScreen: View {
    /// Why it did not open.
    private let trouble: String?
    private let open: () -> Void
    @Environment(\.look) private var look

    public init(trouble: String?, open: @escaping () -> Void) {
        self.trouble = trouble
        self.open = open
    }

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
                    PageText("Girişlerin ve bilgilerin burada. Yalnız sen açabilirsin.", \.body).foregroundStyle(.soft)
                }
                .multilineTextAlignment(.center)
                .padding(.horizontal, 28)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, trouble == nil ? 96 : 40)
            .padding(.bottom, 40)
            if let trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            MainButton("Face ID ile aç", action: open)
        }
    }
}

/// Everything that is kept, by what it is. While there is nothing: what can be.
public struct VaultScreen: View {
    private let entries: [VaultEntry]
    /// Why nothing of it is used at the moment.
    private let notice: String?

    public init(entries: [VaultEntry], notice: String?) {
        self.entries = entries
        self.notice = notice
    }

    public var body: some View {
        let logins = entries.filter { $0.kind == .login }, own = entries.filter { $0.kind != .login }
        PageScreen("Kasa") {
            if let notice { PageGroup { StatusLine(.mac, notice, tone: .calm) } }
            if entries.isEmpty {
                PageGroup {
                    HeroRow(.vault, title: "Parolanı yapay zekâ görmez", detail: "Bu telefonda kilitli durur. Yapay zekâ yalnız kaydın adını bilir.", tone: .calm)
                    StatusLine(.shield, "Bir yere yazmadan önce sorarım, sen Face ID ile onaylarsın.", tone: .calm)
                }
                VaultKinds(header: "Kendin ekle")
            }
            if !logins.isEmpty { PageGroup("Girişler", note: "Girmeden önce hep sorarım.") { ForEach(logins) { VaultRow(entry: $0) } } }
            if !own.isEmpty { PageGroup("Bilgilerin", note: "Yazmadan önce hep sorarım.") { ForEach(own) { VaultRow(entry: $0) } } }
        }
    }
}

/// The page "Kasaya ekle".
public struct VaultAddScreen: View {
    public init() {}

    public var body: some View { PageScreen("Kasaya ekle") { VaultKinds(header: nil) } }
}

private struct VaultKinds: View {
    let header: String?

    var body: some View {
        PageGroup(header, note: "Kart, banka ve kimlik numarası ile doğrulama kodu saklamam.") {
            ForEach(VaultKind.allCases, id: \.self) { kind in LinkRow(RowLabel(kind.title).sign(kind.glyph), to: VaultPlace.new(kind)) }
        }
    }
}

private struct VaultRow: View {
    let entry: VaultEntry
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if entry.kind == .login {
            LinkRow(to: VaultPlace.entry(entry.id)) {
                HStack(spacing: PageMetrics.gap) {
                    if !textSize.isAccessibilitySize { tile }
                    RowFace(RowLabel(entry.name).detail(entry.place?.breakingAtDots))
                }
            }
        } else {
            LinkRow(RowLabel(entry.name).sign(entry.kind.glyph), to: VaultPlace.entry(entry.id))
        }
    }

    /// The first letter of a login on a small plate.
    private var tile: some View {
        Text(entry.name.prefix(1))
            .typeset(\.heading)
            .dynamicTypeSize(.large)
            .foregroundStyle(.soft)
            .frame(width: 38, height: 38)
            .background(.quiet, in: Plate(radius: min(look.corners.button, 11), style: look.corners.style, inset: 0))
            .accessibilityHidden(true)
    }
}

/// One entry: who gets it and where it may go. Whoever removes it is asked by the app.
public struct VaultEntryScreen: View {
    private let entry: VaultEntry
    /// What is in it, by the names of the parts, for as long as he looks at it. Nil: hidden.
    private let values: [String: String]?
    private let trouble: String?
    private let show: () -> Void
    private let remove: () -> Void

    public init(entry: VaultEntry, values: [String: String]?, trouble: String?, show: @escaping () -> Void, remove: @escaping () -> Void) {
        self.entry = entry
        self.values = values
        self.trouble = trouble
        self.show = show
        self.remove = remove
    }

    public var body: some View {
        PageScreen(entry.name) {
            PageGroup {
                ForEach(entry.parts, id: \.self) { ValueRow(RowLabel($0.asTitle).value(values?[$0] ?? "Gizli")) }
                if let trouble { StatusLine(.warning, trouble, tone: .urgent) }
                if values == nil { ButtonRow("Face ID ile göster", action: show) }
                LinkRow("Değiştir", to: VaultPlace.edit(entry.id))
            }
            PageGroup("Nereye yazılır", note: entry.place == nil ? "Her seferinde yeri görür, Face ID ile onaylarsın." : "Başka bir yere yazmam.") {
                ValueRow(entry.place.map { RowLabel($0.breakingAtDots) } ?? "Onayladığın yere")
            }
            PageGroup("Kim ne görür") {
                ValueRow(RowLabel("Sen").sign(.person).value("Hepsi"))
                ValueRow(RowLabel("Yapay zekâ").sign(.brain).value("Yalnız adı"))
                ValueRow(RowLabel("Yazdığım yer").sign(.globe).value("Yazılanlar"))
            }
            // by itself, as on the other pages: a tap a little too low must not delete
            PageGroup { DangerRow("Kaydı sil", action: remove) }
        }
    }
}

/// Where he writes an entry or changes one.
public struct VaultFormScreen: View {
    private let kind: VaultKind
    /// The parts that are kept already.
    private let kept: [String]
    @Binding private var draft: VaultDraft
    private let trouble: String?
    private let save: () -> Void

    public init(kind: VaultKind, kept: [String], draft: Binding<VaultDraft>, trouble: String?, save: @escaping () -> Void) {
        self.kind = kind
        self.kept = kept
        _draft = draft
        self.trouble = trouble
        self.save = save
    }

    public var body: some View {
        PageScreen(kept.isEmpty ? kind.title : "Değiştir") {
            PageGroup("Ad", note: "Yapay zekâ yalnız bu adı görür. İçine gizli bir şey yazma.") { ExactRow("Kaydın adı", text: $draft.name) }
            if kind == .login {
                PageGroup("Site ya da uygulama", note: "Yalnız buraya yazarım. Sitenin adresini Safari'de göründüğü gibi yaz.") { ExactRow("Adres ya da uygulamanın adı", text: $draft.place) }
            }
            PageGroup("Saklanacaklar", note: kept.isEmpty ? "Bu telefonda kilitli durur, yedeklere girmez." : "Boş bıraktığın eskisi gibi kalır.") {
                ForEach(kind.parts, id: \.name) { part in
                    let name = kept.contains(part.name) ? "\(part.name.asTitle) (kayıtlı)" : part.name.asTitle
                    if part.isSecret { SecretRow(name, text: value(of: part)) } else { ExactRow(name, text: value(of: part)) }
                }
            }
            if let trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            MainButton(kept.isEmpty ? "Kasaya ekle" : "Kaydet", action: save)
        }
    }

    private func value(of part: VaultKind.Part) -> Binding<String> { Binding { draft.values[part.name] ?? "" } set: { draft.values[part.name] = $0 } }
}
