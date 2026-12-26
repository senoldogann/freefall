import Looks
import SwiftUI

/// The vault in every state worth a look. Every name, place, card and shop is made up.
@MainActor
enum VaultSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("vault-locked", bar: .back) { VaultLockedScreen() },
            PageSample("vault", bar: .backAndAdd) { VaultScreen(state: state) },
            PageSample("vault-entry", bar: .back) {
                VaultEntryScreen(entry: state.logins[0], places: [("mercan.example", "12 Aralık'ta ekledin"), ("uye.mercan.example", "20 Aralık'ta ekledin")], lastUse: "Bugün 09.12")
            },
            PageSample("vault-card", bar: .back) { VaultCardScreen() },
            PageSample("vault-start", bar: .back) { VaultStartScreen() },
        ]
    }

    static let state = VaultState(
        cards: [
            VaultEntry("Ana kart", detail: "Örnek Banka", glyph: .card, step: .face),
            VaultEntry("İnternet kartı", detail: "Deneme Bank", glyph: .card, step: .face),
        ],
        logins: [
            VaultEntry("Mercan Market", detail: "mercan.example", glyph: nil, step: .face),
            VaultEntry("Kitap Durağı", detail: "kitapduragi.example", glyph: nil, step: .planned),
            VaultEntry("Tiyatro bileti", detail: "sahne.example", glyph: nil, step: .face),
        ],
        otherLogins: 6,
        locked: [VaultEntry("Kimlik numarası", detail: nil, glyph: .person, step: .face), VaultEntry("IBAN", detail: nil, glyph: .bank, step: .face)],
        known: [
            VaultEntry("Ev adresi", detail: nil, glyph: .house, step: nil), VaultEntry("Telefon", detail: nil, glyph: .phone, step: nil),
            VaultEntry("Plaka", detail: nil, glyph: .car, step: nil), VaultEntry("Bedenlerim", detail: nil, glyph: .shirt, step: nil),
        ],
        lastUse: "Bugün 09.12"
    )
}
