#if os(macOS)
import Looks
import SwiftUI

/// What the owner sees while something from the vault is used. Nothing of it is on these screens, because iOS lets nobody draw
/// over another app: the site shows its own form, and Freefall speaks through the island.
@MainActor
public enum VaultMoments {
    public static let purchase = VaultPurchase(
        shop: "Mercan Market", place: "mercan.example", amount: "349,90 TL",
        goods: [.init(name: "Çekirdek kahve, 500 g", price: "279,90 TL"), .init(name: "Kâğıt filtre, 100 adet", price: "70,00 TL")],
        card: "Ana kart", cardEnding: "9010", address: "Ev", street: "Çınar Sokak 4, Örnekköy", request: "Mercan'dan çekirdek kahve ve filtre al"
    )

    /// Before the job: one approval for all it needs, then his face.
    public static let signIn = VaultSignIn(question: "Mercan Market'e gireyim mi?", place: "mercan.example", request: "Mercan'daki siparişim nerede?")

    public static var signingIn: HomeState {
        state(.working, status: "Kasadan giriş yapıyorum", inquiry: nil, notices: [.covered], steps: [
            JobStep(title: "mercan.example adresini aç", state: .done),
            JobStep(title: "Mercan Market girişini yaz", state: .running),
            JobStep(title: "Siparişinin yerine bak", state: .waiting),
        ])
    }

    private static func state(_ phase: Phase, status: String, inquiry: Inquiry?, notices: [Notice], steps: [JobStep]) -> HomeState {
        var state = HomeState(flight: Flight(phase: phase, altitude: 0.45, heard: "Mercan'daki siparişim nerede?", status: status, inquiry: inquiry), notices: notices, needsPermission: false, hasPast: false)
        state.steps = steps
        return state
    }
}

/// The site that is signed in to, with the island open above it.
public struct SigningInPicture: View {
    private let outfit: Outfit
    @Environment(\.colorScheme) private var scheme

    public init(outfit: Outfit) { self.outfit = outfit }

    private var island: IslandState {
        var state = IslandState(phase: .working, text: "Mercan Market girişini kasadan yazıyorum", altitude: 0.45, inquiry: nil, outfit: outfit, doing: .writing)
        state.isCovered = true
        return state
    }

    public var body: some View {
        let isDark = scheme == .dark
        let paper = isDark ? Color(white: 0.11) : .white, field = isDark ? Color(white: 0.2) : Color(white: 0.94)
        VStack(alignment: .leading, spacing: 14) {
            Text(verbatim: "Mercan Market").font(.system(size: 20, weight: .bold)).padding(.bottom, 26)
            Text(verbatim: "Hesabına gir").font(.system(size: 30, weight: .bold)).padding(.bottom, 8)
            ForEach(["E-posta", "Parola"], id: \.self) { name in
                Text(name).foregroundStyle(.secondary).padding(.horizontal, 16).frame(maxWidth: .infinity, minHeight: 54, alignment: .leading).background(field, in: .rect(cornerRadius: 10))
            }
            Text(verbatim: "Giriş yap").fontWeight(.semibold).foregroundStyle(paper).frame(maxWidth: .infinity, minHeight: 54).background(.primary, in: .rect(cornerRadius: 10))
            Text(verbatim: "Parolamı unuttum").foregroundStyle(.secondary).padding(.top, 4)
            Spacer()
            Text(verbatim: "mercan.example").frame(maxWidth: .infinity, minHeight: 48).background(field, in: .rect(cornerRadius: 24)).padding(.bottom, 44)
        }
        .font(.system(size: 17))
        .foregroundStyle(.primary)
        .padding(.horizontal, 24)
        .padding(.top, 176)
        .frame(width: Model.large.size.width, height: Model.large.size.height)
        .background(paper)
        .overlay(alignment: .top) {
            ExpandedIsland(state: island).padding(.top, 14)
        }
        .overlay(alignment: .bottom) { Capsule().fill(.primary).frame(width: 150, height: 5).padding(.bottom, 8) }
        .environment(\.locale, Locale(identifier: "tr_TR"))
    }
}
#endif
