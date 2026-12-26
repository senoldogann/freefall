import SwiftUI

/// Finds out in ten minutes whether Freefall can work on this phone from within, also where there is no Wi-Fi.
@main
struct ProbeApp: App {
    var body: some Scene { WindowGroup { TrialView() } }
}

struct TrialView: View {
    @Environment(\.scenePhase) private var scenePhase
    @State private var runner = Runner()

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text("Hücresel deneme").font(.largeTitle.bold())
                content
            }
            .padding(24)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .safeAreaInset(edge: .bottom) { button.padding(24).background(.background) }
        .task { await runner.resume() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { runner.leaves() }
            if phase == .active { runner.returns() }
        }
    }

    @ViewBuilder private var content: some View {
        switch runner.step {
        case .looking: ProgressView()
        case .ready:
            Text("Freefall'ın ekranı telefonun içinden okuyup okuyamadığını ve bağlantının dışarıda yaşayıp yaşamadığını ölçer. Yaklaşık 10 dakika sürer.")
            Note("Wi-Fi'ı Ayarlar'dan kapat. Hücresel veri ve Tailscale açık kalsın.")
            Note("Her adımı burada tek tek göstereceğim; bitince kendiliğinden sıradakine geçer.")
            Note("Deneme boyunca Tailscale kapanır. Sonunda yeniden açman gerekecek.")
            Note("Ekranda ne yazdığı hiçbir yere kaydedilmez, yalnızca kaç öğe olduğu ve ne kadar sürdüğü.")
        case let .preparing(what), let .ending(what):
            HStack(spacing: 12) { ProgressView(); Text(what) }
        case .running: running
        case .told: Text("Sonuç Mac'inde. Bu uygulamayı silebilirsin.")
        case let .untold(why):
            Text("Bitti").font(.title2.bold())
            Text("Uçak modu kapalı olsun. Tailscale'i aç, buraya dön ve sonucu gönder.")
            if !why.isEmpty { Text(why).foregroundStyle(.secondary) }
        case let .failed(why):
            Text("Başlayamadım").font(.title2.bold())
            Text(why)
        }
    }

    @ViewBuilder private var running: some View {
        let status = runner.status
        if runner.hasEnded {
            Todo("Tünel kapandı", "Bu da bir sonuç. Bitir'e dokun.")
        } else if status.openedOver == nil, status.network == .wifi {
            Todo("Wi-Fi'ı kapat", "Ayarlar'dan kapat. Ölçmek istediğim, Wi-Fi olmadan ne olduğu.")
        } else if status.secondsInVain >= 30, status.openedOver == nil {
            Todo("Açılmadı", "Bu da bir sonuç. Uçak modunu kapat ve Bitir'e dokun.")
        } else {
            switch runner.next {
            case .goOffline where status.network == .none: Todo("Bağlanıyorum", "Uçak modu açık kalsın.")
            case .goOffline: Todo("Uçak modunu aç", "Denetim Merkezi'nden aç ve buraya dön. Bağlanınca telefon titrer.")
            case .comeBack: Todo("Bağlandı. Şimdi uçak modunu kapat", "Kapatınca buraya dön.")
            case .lookAround: Todo("Başka bir uygulamada gezin", "Bir dakika kadar, örneğin Ayarlar'da. Sonra buraya dön.")
            case .lock: Todo("Telefonu kilitle", "Üç dakika kilitli kalsın. Sonra aç ve buraya dön.")
            case .outage: Todo("Uçak modunu bir dakika aç", status.network == .none ? "Bir dakika dolunca kapat." : "Sonra kapat ve buraya dön.")
            case .wait: Todo("Biraz bekle", "Bağlantının geri gelip gelmediğine bakıyorum, bir dakikadan az sürer.")
            case .done: Todo("Tamam", "Hepsi bu. Bitir'e dokun.")
            }
        }
        if status.openedOver != nil {
            Grid(alignment: .leading, horizontalSpacing: 20, verticalSpacing: 10) {
                Row("Durum", title(of: status.phase))
                Row("Bağlanma", status.toOpen.map { "\(Int($0)) ms" } ?? "-")
                Row("Bir sayfayı okuma", status.read.map { "\(Int($0)) ms" } ?? "-")
                Row("Kopma", "\(status.losses)")
            }
        }
    }

    /// Whether there is nothing more to find out.
    private var isOver: Bool {
        runner.hasEnded || runner.next == .done || (runner.status.secondsInVain >= 30 && runner.status.openedOver == nil)
    }

    private func title(of phase: Trial.Status.Phase) -> String {
        switch phase {
        case .silent: "Yanıt vermiyor"
        case .lost: "Koptu, yeniden deniyorum"
        case .waiting, .opening, .open: "Bağlı"
        }
    }

    @ViewBuilder private var button: some View {
        switch runner.step {
        case .ready, .failed: Big("Başla") { runner.begin() }
        case .running where isOver: Big("Bitir") { runner.end() }
        case .running: Button("Erken bitir") { runner.end() }.frame(maxWidth: .infinity)
        case .untold: Big("Sonucu gönder") { runner.tell() }
        case .looking, .preparing, .ending, .told: EmptyView()
        }
    }
}

private struct Todo: View {
    let title: String, how: String
    init(_ title: String, _ how: String) { (self.title, self.how) = (title, how) }
    var body: some View {
        Text(title).font(.title.bold())
        Text(how).font(.title3)
    }
}

private struct Note: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Label(text, systemImage: "circle.fill").labelStyle(Dotted()) }
}

private struct Dotted: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            configuration.icon.font(.system(size: 6)).foregroundStyle(.secondary)
            configuration.title
        }
    }
}

private struct Row: View {
    let name: String, value: String
    init(_ name: String, _ value: String) { (self.name, self.value) = (name, value) }
    var body: some View { GridRow { Text(name).foregroundStyle(.secondary); Text(value).bold().monospacedDigit() } }
}

private struct Big: View {
    let title: String, action: () -> Void
    init(_ title: String, action: @escaping () -> Void) { (self.title, self.action) = (title, action) }
    var body: some View {
        Button(action: action) { Text(title).font(.headline).frame(maxWidth: .infinity, minHeight: 36) }
            .buttonStyle(.borderedProminent)
    }
}
