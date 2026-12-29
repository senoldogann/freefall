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
        PageScreen(localized("Kasa")) {
            VStack(spacing: 22) {
                Sign(.vault)
                    .typeset(\.number)
                    .dynamicTypeSize(.accessibility2)
                    .foregroundStyle(.signalText)
                    .frame(width: 124, height: 124)
                    .background(.card, in: look.corners[\.card])
                    .overlay { look.corners[\.card].strokeBorder(.line, lineWidth: 1) }
                VStack(spacing: 6) {
                    PageText(localized("Kilitli"), \.question)
                    PageText(localized("Girişlerin ve bilgilerin burada. Yalnız sen açabilirsin."), \.body).foregroundStyle(.soft)
                }
                .multilineTextAlignment(.center)
                .padding(.horizontal, 28)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, trouble == nil ? 96 : 40)
            .padding(.bottom, 40)
            if let trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            MainButton(localized("Face ID ile aç"), action: open)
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
        PageScreen(localized("Kasa")) {
            if let notice { PageGroup { StatusLine(.mac, notice, tone: .calm) } }
            if entries.isEmpty {
                PageGroup {
                    HeroRow(.vault, title: localized("Parolanı yapay zekâ görmez"), detail: localized("Bu telefonda kilitli durur. Yapay zekâ yalnız kaydın adını bilir."), tone: .calm)
                    StatusLine(.shield, localized("Bir yere yazmadan önce sorarım, sen Face ID ile onaylarsın."), tone: .calm)
                }
                VaultKinds(header: localized("Kendin ekle"))
            }
            if !logins.isEmpty { PageGroup(localized("Girişler"), note: localized("Girmeden önce hep sorarım.")) { ForEach(logins) { VaultRow(entry: $0) } } }
            if !own.isEmpty { PageGroup(localized("Bilgilerin"), note: localized("Yazmadan önce hep sorarım.")) { ForEach(own) { VaultRow(entry: $0) } } }
        }
    }
}

/// The page "Kasaya ekle".
public struct VaultAddScreen: View {
    public init() {}

    public var body: some View { PageScreen(localized("Kasaya ekle")) { VaultKinds(header: nil) } }
}

private struct VaultKinds: View {
    let header: String?

    var body: some View {
        PageGroup(header, note: localized("Kart, banka ve kimlik numarası ile doğrulama kodu saklamam.")) {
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
                ForEach(entry.parts, id: \.self) { ValueRow(RowLabel($0.asTitle).value(values?[$0] ?? localized("Gizli"))) }
                if let trouble { StatusLine(.warning, trouble, tone: .urgent) }
                if values == nil { ButtonRow(RowLabel(localized("Face ID ile göster")), action: show) }
                LinkRow(RowLabel(localized("Değiştir")), to: VaultPlace.edit(entry.id))
            }
            PageGroup(localized("Nereye yazılır"), note: entry.place == nil ? localized("Her seferinde yeri görür, Face ID ile onaylarsın.") : localized("Başka bir yere yazmam.")) {
                ValueRow(entry.place.map { RowLabel($0.breakingAtDots) } ?? RowLabel(localized("Onayladığın yere")))
            }
            PageGroup(localized("Kim ne görür")) {
                ValueRow(RowLabel(localized("Sen")).sign(.person).value(localized("Hepsi")))
                ValueRow(RowLabel(localized("Yapay zekâ")).sign(.brain).value(localized("Yalnız adı")))
                ValueRow(RowLabel(localized("Yazdığım yer")).sign(.globe).value(localized("Yazılanlar")))
            }
            // by itself, as on the other pages: a tap a little too low must not delete
            PageGroup { DangerRow(localized("Kaydı sil"), action: remove) }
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
        PageScreen(kept.isEmpty ? kind.title : localized("Değiştir")) {
            PageGroup(localized("Ad"), note: localized("Yapay zekâ yalnız bu adı görür. İçine gizli bir şey yazma.")) { ExactRow(localized("Kaydın adı"), text: $draft.name) }
            if kind == .login {
                PageGroup(localized("Site ya da uygulama"), note: localized("Yalnız buraya yazarım. Sitenin adresini Safari'de göründüğü gibi yaz.")) { ExactRow(localized("Adres ya da uygulamanın adı"), text: $draft.place) }
            }
            PageGroup(localized("Saklanacaklar"), note: kept.isEmpty ? localized("Bu telefonda kilitli durur, yedeklere girmez.") : localized("Boş bıraktığın eskisi gibi kalır.")) {
                ForEach(kind.parts(like: kept), id: \.name) { part in
                    let name = kept.contains(part.name) ? localized("\(part.name.asTitle) (kayıtlı)") : part.name.asTitle
                    if part.isSecret { SecretRow(name, text: value(of: part)) } else { ExactRow(name, text: value(of: part)) }
                }
            }
            if let trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
            MainButton(kept.isEmpty ? localized("Kasaya ekle") : localized("Kaydet"), action: save)
        }
    }

    private func value(of part: VaultKind.Part) -> Binding<String> { Binding { draft.values[part.name] ?? "" } set: { draft.values[part.name] = $0 } }
}
