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
    }

    @ViewBuilder private var content: some View {
        switch runner.step {
        case .ready:
            Text("Freefall'ın ekranı telefonun içinden okuyup okuyamadığını ve bağlantının dışarıda yaşayıp yaşamadığını ölçer. Yaklaşık 10 dakika sürer.")
            Note("Deneme boyunca Tailscale kapanır. Sonunda yeniden açman gerekecek.")
            Note("Ekranda ne yazdığı hiçbir yere kaydedilmez, yalnızca kaç öğe olduğu ve ne kadar sürdüğü.")
            Note("Wi-Fi kapalıyken başla.")
        case let .preparing(what):
            HStack(spacing: 12) { ProgressView(); Text(what) }
        case .running: running
        case .ending:
            HStack(spacing: 12) { ProgressView(); Text("Sonucu Mac'ine gönderiyorum") }
        case let .told(text): Text(text)
        case let .untold(why):
            Text("Bitti. Şimdi Tailscale'i aç, buraya dön ve sonucu gönder.")
            Text(why).foregroundStyle(.secondary)
        case let .failed(why):
            Text("Başlayamadım.").font(.headline)
            Text(why)
        }
    }

    @ViewBuilder private var running: some View {
        let status = runner.status
        switch status.phase {
        case .waiting, .opening:
            Text("Hücresel veriyi kapat").font(.title2.bold())
            Text("Denetim Merkezi'ni aç, hücresel veri simgesine dokun ve buraya dön. Bağlanınca telefon titrer; genellikle bir saniye sürer.")
            Text(status.why).font(.footnote).foregroundStyle(.secondary)
        case .open, .lost:
            Text(status.phase == .open ? "Bağlandı" : "Bağlantı koptu").font(.title2.bold())
            if status.isOnMobileDataOnly || status.phase == .lost { EmptyView() } else { Text("Hücresel veriyi yeniden aç.").font(.headline) }
            Grid(alignment: .leading, horizontalSpacing: 20, verticalSpacing: 10) {
                Row("Bağlanma", status.toOpen.map { "\(Int($0)) ms" } ?? "-")
                Row("Bir sayfayı okuma", status.read.map { "\(Int($0)) ms" } ?? "-")
                Row("Kopma", "\(status.losses)")
                Row("Bellek", "\(status.megabytes) MB")
            }
            Text("Şimdi sırayla:").font(.headline)
            Note("Başka uygulamalarda 2 dakika gezin.")
            Note("Telefonu 3 dakika kilitle.")
            Note("Uçak modunu 1 dakika aç, sonra kapat.")
            Note("Buraya dön ve Bitir'e dokun.")
        }
    }

    @ViewBuilder private var button: some View {
        switch runner.step {
        case .ready, .failed: Big("Başla") { runner.begin() }
        case .running: Big("Bitir") { runner.end() }
        case .untold: Big("Sonucu gönder") { Task { await runner.tell() } }
        case .preparing, .ending, .told: EmptyView()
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
