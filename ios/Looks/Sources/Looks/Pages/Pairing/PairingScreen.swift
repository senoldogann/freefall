import SwiftUI

/// The page on which the owner pairs this phone with Freefall, so that no computer has to do it: one button, and then what he does in Settings.
public struct PairingScreen: View {
    private let state: PairingState
    private let begin: () -> Void

    public init(state: PairingState, begin: @escaping () -> Void) {
        self.state = state
        self.begin = begin
    }

    public var body: some View {
        let hero = state.hero
        PageScreen("Eşleşme") {
            PageGroup {
                HeroRow(hero.glyph, title: hero.title, detail: hero.detail, tone: hero.tone)
                switch state {
                case .notYet: ButtonRow(RowLabel("Başlat").sign(.key), action: begin)
                case .failed, .ended: ButtonRow(RowLabel("Yeniden başlat").sign(.key), action: begin)
                case .waiting, .done: EmptyView()
                }
            }
            if case let .waiting(name) = state {
                PageGroup("Şimdi") {
                    VStack(alignment: .leading, spacing: 0) {
                        StepList(PairingState.steps(name))
                        StepNote("Satır görünmüyorsa Geliştirici Modu'ndan geri çıkıp yeniden gir.")
                    }
                    .padding(.vertical, 10)
                }
            }
            if state == .notYet {
                PageGroup("Bilmen gereken") {
                    StatusLine(.globe, "Wi-Fi açık olsun.", tone: .calm)
                    StatusLine(.lock, "Onayın bu telefonda kalır, yedeğe bile girmez.", tone: .calm)
                    StatusLine(.shield, "Geri almak için Ayarlar, Genel, Aktar veya Sıfırla, Sıfırla altında “Konum ve Gizliliği Sıfırla”ya dokunursun. Bütün uygulamaların izinleri de sıfırlanır.", tone: .calm)
                }
            }
        }
    }
}
