import Looks
import SwiftUI

/// The page "Kasa" and those behind it. Until he has shown his face, and again after he was away for a while, each of them shows nothing but the lock.
struct VaultPage: View {
    let assistant: Assistant

    /// Why the vault is of no use while a Mac does the requests.
    private var notice: String? {
        if assistant.isByItself { return nil }
        // a build without the tunnel has no switch to name
        return Build.hasTunnel ? localized("İsteklerini Mac'in yaparken kasayı kullanmam. “Mac olmadan çalış” açıkken kullanırım.") : localized("İsteklerini Mac'in yaparken kasayı kullanmam.")
    }

    var body: some View {
        Behind(vault: assistant.vault) {
            VaultScreen(entries: assistant.vault.entries.map(\.shown), notice: notice)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) { NavigationLink(value: VaultPlace.add) { Label { Text(localized("Kasaya ekle")) } icon: { Sign(.plus) } } }
                }
        }
        .navigationDestination(for: VaultPlace.self) { place in
            Behind(vault: assistant.vault) {
                switch place {
                case .add: VaultAddScreen()
                case let .new(kind): VaultFormPage(assistant: assistant, kind: kind, old: nil)
                case let .entry(id): if let entry = assistant.vault.entry(id) { VaultEntryPage(vault: assistant.vault, entry: entry) }
                case let .edit(id): if let entry = assistant.vault.entry(id) { VaultFormPage(assistant: assistant, kind: entry.kind, old: entry) }
                }
            }
        }
    }
}

private struct Behind<Page: View>: View {
    let vault: Vault
    @ViewBuilder let page: Page
    @State private var trouble: String?
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        if vault.isOpen {
            // iOS takes a picture of the app when he leaves it
            page.overlay { if scenePhase != .active { Rectangle().fill(.page).ignoresSafeArea() } }
        } else {
            VaultLockedScreen(trouble: trouble) {
                Task {
                    do { if try await vault.unlock() { trouble = nil } } catch { trouble = error.localizedDescription }
                }
            }
        }
    }
}

private struct VaultEntryPage: View {
    let vault: Vault
    let entry: Vault.Entry
    @State private var values: [String: String]?
    @State private var trouble: String?
    @State private var doomed: Vault.Entry?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VaultEntryScreen(entry: entry.shown, values: values, trouble: trouble, show: show) { doomed = entry }
            .modifier(Removal(title: localized("Kayıt silinsin mi?"), word: localized("Sil"), doomed: $doomed, name: { localized("\($0.name). İçindekiler de silinir, geri getiremem.") }, remove: remove))
            .onDisappear { values = nil }
    }

    private func show() {
        Task {
            do { (values, trouble) = (try await vault.values(of: entry, why: localized("\(entry.name) kaydını göstermek için")), nil) } catch { trouble = error.localizedDescription }
        }
    }

    private func remove(_ entry: Vault.Entry) {
        do {
            try vault.remove(entry)
            dismiss()
        } catch { trouble = error.localizedDescription }
    }
}

private struct VaultFormPage: View {
    let assistant: Assistant
    let kind: VaultKind
    let old: Vault.Entry?
    @State private var draft: VaultDraft
    @State private var trouble: String?
    @Environment(\.dismiss) private var dismiss

    init(assistant: Assistant, kind: VaultKind, old: Vault.Entry?) {
        (self.assistant, self.kind, self.old) = (assistant, kind, old)
        draft = VaultDraft(name: old?.name ?? "", place: old?.place?.name ?? "", values: [:])
    }

    var body: some View { VaultFormScreen(kind: kind, kept: old?.parts.map(\.name) ?? [], draft: $draft, trouble: trouble, save: save) }

    private func save() {
        Task {
            // only a name without a dot can be that of an app, and the phone need not be asked for the rest
            let apps = draft.place.contains(".") ? [] : await assistant.installedApps()
            do {
                try assistant.vault.save(draft, kind: kind, in: old, apps: apps)
                dismiss()
            } catch { trouble = error.localizedDescription }
        }
    }
}

private extension Vault {
    func entry(_ id: String) -> Entry? { entries.first { $0.id.uuidString == id } }
}

private extension Vault.Entry {
    var shown: VaultEntry { VaultEntry(id: id.uuidString, kind: kind, name: name, place: place?.name, parts: parts.map(\.name)) }
}

extension Assistant {
    /// By their ids and names. None while the tunnel cannot tell.
    fileprivate func installedApps() async -> [(id: String, name: String)] {
        struct App: Decodable { let bundle_id: String, name: String }
        guard let apps = await ownWay.apps(), let all = try? JSONDecoder().decode([App].self, from: Data(apps.utf8)) else { return [] }
        return all.map { ($0.bundle_id, $0.name) }
    }
}
