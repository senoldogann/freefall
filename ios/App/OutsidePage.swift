import Looks
import SwiftUI

/// Where the owner lets Freefall work on this phone from within, so that it needs no Wi-Fi.
struct OutsidePage: View {
    let ownWay: OwnWay
    @State private var problem: String?
    @State private var isBusy = false
    @Environment(\.openURL) private var openURL
    @Environment(\.colors) private var colors
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        Page {
            Section {
                Toggle("Dışarıda da çalış", isOn: Binding(get: { ownWay.isOn }, set: turn)).tint(colors.deep).disabled(isBusy)
            } footer: {
                Footer(problem.map { "\($0)" } ?? "Ekranı telefonun içinden okur ve dokunurum, Wi-Fi gerekmez. Okuduğum sayfa bugünkü gibi Mac'ine, oradan da düşünen modele gider. iOS bir kez VPN izni sorar. Tailscale uygulaması bu sırada kapanır, onun işini de ben görürüm.")
            }
            if ownWay.isOn {
                Section {
                    LabeledContent("Bu telefon") { Text(ownWay.state.hasWay ? "Hazır" : ownWay.state.isIntroduced ? "Kapı kapalı" : "Mac'i bekliyor").foregroundStyle(.soft) }
                } footer: {
                    if let hint { Footer(hint) }
                }
                Section {
                    LabeledContent("Tailscale ağın") {
                        if ownWay.state.address != nil {
                            Text("Bağlı").foregroundStyle(.soft)
                        } else {
                            PageButton("Giriş yap", action: join)
                        }
                    }
                } footer: {
                    Footer(ownWay.state.problem.map { "Ağına giremedim: \($0)" } ?? "Tailscale'de kullandığın hesapla bir kez giriş yap; Mac'ine ve öteki cihazlarına eskisi gibi ulaşırsın.")
                }
            }
        }
        .navigationTitle("Dışarıda")
        .onChange(of: scenePhase) { _, phase in if phase == .active { ownWay.look() } }
        .onChange(of: ownWay.state.login) { _, page in if let page, isBusy { open(page) } }
    }

    private var hint: LocalizedStringKey? {
        guard !ownWay.state.hasWay else { return nil }
        if !ownWay.state.isIntroduced { return "Mac'ine bir kez bağlanınca bu telefonun kendi kapısını nasıl açacağımı öğrenirim." }
        return ownWay.state.isShutOut ? "iOS bu kapıyı mobil veri açıkken açmıyor. Uçak modunu birkaç saniye aç ve kapat; sonra açık kalır." : "Kapıyı açıyorum."
    }

    private func turn(on isOn: Bool) {
        problem = nil
        isBusy = true
        Task {
            do { try await isOn ? ownWay.turnOn() : ownWay.turnOff() } catch { problem = error.localizedDescription }
            isBusy = false
        }
    }

    private func join() {
        problem = nil
        if let page = ownWay.state.login { return open(page) }
        isBusy = true
        Task {
            do { try await ownWay.askForLogin() } catch {
                problem = error.localizedDescription
                isBusy = false
            }
        }
    }

    private func open(_ page: URL) {
        isBusy = false
        openURL(page)
    }
}
