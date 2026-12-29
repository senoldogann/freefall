import SwiftUI

/// The page "Beyin": who thinks now and how well, and who else could. Its rows lead to a `BrainPlace`.
public struct BrainScreen: View {
    private let state: BrainState

    public init(state: BrainState) { self.state = state }

    public var body: some View {
        PageScreen(localized("Beyin")) {
            if !state.isMacThere { MacIsAway() }
            Group {
                if let used = state.used {
                    PageGroup(localized("Şu an kullanılan"), note: localized("Cevap vermezse kendiliğimden başkasına geçmem, sana söylerim.")) {
                        LinkRow(to: BrainPlace(id: used.offer.id)) { HeroLabel(.brain, title: used.offer.name, detail: used.summary, tone: .calm) }
                        ValueRow(used.trial?.label ?? RowLabel(localized("Sınav")).value(localized("Yapılmadı")))
                        ValueRow(RowLabel(localized("Sözlerin ve ekranın")).value(used.destination))
                    }
                }
                group(localized("Aboneliğinle"), .plan)
                group(localized("Kendi anahtarınla"), .key)
                group(localized("Mac'inde"), .onMac)
            }
            .disabled(!state.isMacThere)
        }
    }

    @ViewBuilder
    private func group(_ header: String, _ terms: BrainOffer.Terms) -> some View {
        let rows = state.others(with: terms)
        if !rows.isEmpty {
            PageGroup(header) { ForEach(rows) { LinkRow($0.label, to: BrainPlace(id: $0.id)) } }
        }
    }
}

struct MacIsAway: View {
    var body: some View {
        PageGroup { StatusLine(.warning, localized("Beyin Mac'inden çalışır. Ona bağlanınca değiştirebilirsin."), tone: .urgent) }
    }
}
