import SwiftUI

/// Finds out in ten minutes whether Freefall can work on this phone from within, also where there is no Wi-Fi.
@main
struct ProbeApp: App {
    var body: some Scene { WindowGroup { TrialView() } }
}

struct TrialView: View {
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
    }

    @ViewBuilder private var content: some View {
        switch runner.step {
        case .looking: ProgressView()
        case .ready:
            Text("Freefall'ın ekranı telefonun içinden okuyup okuyamadığını ve bağlantının dışarıda yaşayıp yaşamadığını ölçer. Yaklaşık 10 dakika sürer.")
            Note("Wi-Fi'ı kapat, hücresel veri ve Tailscale açık kalsın.")
            Note("Deneme boyunca Tailscale kapanır. Sonunda yeniden açman gerekecek.")
            Note("Ekranda ne yazdığı hiçbir yere kaydedilmez, yalnızca kaç öğe olduğu ve ne kadar sürdüğü.")
        case let .preparing(what), let .ending(what):
            HStack(spacing: 12) { ProgressView(); Text(what) }
        case .running: running
        case .told: Text("Sonuç Mac'inde. Bu uygulamayı silebilirsin.")
        case let .untold(why):
            Text("Bitti").font(.title2.bold())
            Text("Hücresel veri açık olsun. Tailscale'i aç, buraya dön ve sonucu gönder.")
            if !why.isEmpty { Text(why).foregroundStyle(.secondary) }
        case let .failed(why):
            Text("Başlayamadım").font(.title2.bold())
            Text(why)
        }
    }

    @ViewBuilder private var running: some View {
        let status = runner.status
        if runner.hasEnded {
            Text("Tünel kapandı").font(.title2.bold())
            Text("Bu da bir sonuç. Bitir'e dokun.")
        } else if status.openedOver == nil {
            if status.network == .wifi {
                Text("Wi-Fi'ı kapat").font(.title2.bold())
                Text("Ayarlar'dan kapat. Ölçmek istediğim, Wi-Fi olmadan ne olduğu.")
            } else if status.secondsInVain >= 30 {
                Text("Açılmadı").font(.title2.bold())
                Text("Bu da bir sonuç. Hücresel veriyi yeniden aç ve Bitir'e dokun.")
            } else if status.network == .none {
                HStack(spacing: 12) { ProgressView(); Text("Bağlanmayı deniyorum") }
            } else {
                Text("Hücresel veriyi kapat").font(.title2.bold())
                Text("Denetim Merkezi'ni aç, hücresel veri simgesine dokun ve buraya dön. Bağlanınca telefon titrer.")
            }
        } else {
            Text(title(of: status.phase)).font(.title2.bold())
            if status.network == .none { Text("Hücresel veriyi yeniden aç.").font(.headline) }
            Grid(alignment: .leading, horizontalSpacing: 20, verticalSpacing: 10) {
                Row("Bağlanma", status.toOpen.map { "\(Int($0)) ms" } ?? "-")
                Row("Bir sayfayı okuma", status.read.map { "\(Int($0)) ms" } ?? "-")
                Row("Kopma", "\(status.losses)")
                Row("Bellek", "\(status.megabytes) MB")
            }
            Text("Şimdi sırayla:").font(.headline)
            Note("Hücresel veri açıkken başka uygulamalarda 2 dakika gezin.")
            Note("Telefonu 3 dakika kilitle.")
            Note("Uçak modunu 1 dakika aç, sonra kapat ve 1 dakika bekle.")
            Note("Buraya dön ve Bitir'e dokun.")
        }
    }

    private func title(of phase: Trial.Status.Phase) -> String {
        switch phase {
        case .silent: "Bağlantı yanıt vermiyor"
        case .lost: "Bağlantı koptu"
        case .waiting, .opening, .open: "Bağlandı"
        }
    }

    @ViewBuilder private var button: some View {
        switch runner.step {
        case .ready, .failed: Big("Başla") { runner.begin() }
        case .running: Big("Bitir") { runner.end() }
        case .untold: Big("Sonucu gönder") { runner.tell() }
        case .looking, .preparing, .ending, .told: EmptyView()
        }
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
