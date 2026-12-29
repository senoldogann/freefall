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
            PageSample("vault-with-mac", bar: .backAndAdd) { VaultScreen(entries: entries, notice: said("İsteklerini Mac'in yaparken kasayı kullanmam. “Mac olmadan çalış” açıkken kullanırım.", "I don't use the vault while your Mac does your requests. I use it when “Work without a Mac” is on.")) },
            PageSample("vault-add", bar: .back) { VaultAddScreen() },
            PageSample("vault-login", bar: .back) { VaultEntryScreen(entry: entries[0], values: nil, trouble: nil, show: {}, remove: {}) },
            PageSample("vault-address-shown", bar: .back) {
                VaultEntryScreen(entry: entries[2], values: [said("sokak", "street"): said("Çınar Sokak 4", "4 Maple Street"), said("posta kodu", "postal code"): "00001", said("şehir", "city"): said("Örnekköy", "Sampletown")], trouble: nil, show: {}, remove: {})
            },
            form("vault-new-login", .login, kept: [], VaultDraft(name: "Mercan Market", place: "mercan.example", values: [:]), trouble: nil),
            form("vault-change-login", .login, kept: entries[0].parts, VaultDraft(name: "Mercan Market", place: "mercan", values: [:]), trouble: said("“mercan” adında bir uygulama bulamadım. Site ise adresini tam yaz.", "I couldn't find an app called “mercan”. If it's a site, enter its full address.")),
            form("vault-new-address", .address, kept: [], VaultDraft(name: said("Ev adresi", "Home address"), place: "", values: [said("sokak", "street"): said("Çınar Sokak 4", "4 Maple Street")]), trouble: nil),
            PageSample("vault-approval", bar: .nothing) {
                VaultApprovalScreen(request: VaultRequest(question: said("Mercan Market girişini yapayım mı?", "Sign in with Mercan Market?"), place: "mercan.example", parts: said("kullanıcı adı, parola", "username, password"), request: said("Mercan'daki siparişim nerede?", "Where's my order from Mercan?")), trouble: nil, answer: { _ in })
            },
        ]
    }

    private static func form(_ name: String, _ kind: VaultKind, kept: [String], _ draft: VaultDraft, trouble: String?) -> PageSample {
        PageSample(name, bar: .back) { VaultFormScreen(kind: kind, kept: kept, draft: .constant(draft), trouble: trouble, save: {}) }
    }

    private static var entries: [VaultEntry] { [
        VaultEntry(id: "1", kind: .login, name: "Mercan Market", place: "mercan.example", parts: [said("kullanıcı adı", "username"), said("parola", "password")]),
        VaultEntry(id: "2", kind: .login, name: said("Tiyatro bileti", "Theater tickets"), place: said("Sahne", "Stage"), parts: [said("kullanıcı adı", "username"), said("parola", "password")]),
        VaultEntry(id: "3", kind: .address, name: said("Ev adresi", "Home address"), place: nil, parts: [said("sokak", "street"), said("posta kodu", "postal code"), said("şehir", "city")]),
        VaultEntry(id: "4", kind: .plate, name: said("Plaka", "License plate"), place: nil, parts: [said("plaka", "license plate")]),
        VaultEntry(id: "5", kind: .sizes, name: said("Bedenlerim", "My sizes"), place: nil, parts: [said("üst beden", "top size"), said("ayakkabı", "shoe size")]),
    ] }
}
