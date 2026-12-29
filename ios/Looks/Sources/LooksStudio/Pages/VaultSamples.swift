import Looks
import SwiftUI

/// The vault in every state worth a look. Every name, place and value is made up.
@MainActor
enum VaultSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("vault-locked", bar: .back) { VaultLockedScreen(trouble: nil, open: {}) },
            PageSample("vault-first", bar: .backAndAdd) { VaultScreen(entries: [], notice: nil) },
            PageSample("vault", bar: .backAndAdd) { VaultScreen(entries: entries, notice: nil) },
            PageSample("vault-with-mac", bar: .backAndAdd) { VaultScreen(entries: entries, notice: "İsteklerini Mac'in yaparken kasayı kullanmam. “Mac olmadan çalış” açıkken kullanırım.") },
            PageSample("vault-add", bar: .back) { VaultAddScreen() },
            PageSample("vault-login", bar: .back) { VaultEntryScreen(entry: entries[0], values: nil, trouble: nil, show: {}, remove: {}) },
            PageSample("vault-address-shown", bar: .back) {
                VaultEntryScreen(entry: entries[2], values: ["sokak": "Çınar Sokak 4", "posta kodu": "00001", "şehir": "Örnekköy"], trouble: nil, show: {}, remove: {})
            },
            form("vault-new-login", .login, kept: [], VaultDraft(name: "Mercan Market", place: "mercan.example", values: [:]), trouble: nil),
            form("vault-change-login", .login, kept: entries[0].parts, VaultDraft(name: "Mercan Market", place: "mercan", values: [:]), trouble: "“mercan” adında bir uygulama bulamadım. Site ise adresini tam yaz."),
            form("vault-new-address", .address, kept: [], VaultDraft(name: "Ev adresi", place: "", values: ["sokak": "Çınar Sokak 4"]), trouble: nil),
            PageSample("vault-approval", bar: .nothing) {
                VaultApprovalScreen(request: VaultRequest(question: "Mercan Market girişini yapayım mı?", place: "mercan.example", parts: "kullanıcı adı, parola", request: "Mercan'daki siparişim nerede?"), trouble: nil, answer: { _ in })
            },
        ]
    }

    private static func form(_ name: String, _ kind: VaultKind, kept: [String], _ draft: VaultDraft, trouble: String?) -> PageSample {
        PageSample(name, bar: .back) { VaultFormScreen(kind: kind, kept: kept, draft: .constant(draft), trouble: trouble, save: {}) }
    }

    private static let entries = [
        VaultEntry(id: "1", kind: .login, name: "Mercan Market", place: "mercan.example", parts: ["kullanıcı adı", "parola"]),
        VaultEntry(id: "2", kind: .login, name: "Tiyatro bileti", place: "Sahne", parts: ["kullanıcı adı", "parola"]),
        VaultEntry(id: "3", kind: .address, name: "Ev adresi", place: nil, parts: ["sokak", "posta kodu", "şehir"]),
        VaultEntry(id: "4", kind: .plate, name: "Plaka", place: nil, parts: ["plaka"]),
        VaultEntry(id: "5", kind: .sizes, name: "Bedenlerim", place: nil, parts: ["üst beden", "ayakkabı"]),
    ]
}
