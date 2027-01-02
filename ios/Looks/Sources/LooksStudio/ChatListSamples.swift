import Foundation
import Looks
import SwiftUI

/// Invented chat lists, groups and model pickers for `LooksShots` and tests. All names and texts are made up.
public enum ChatListSamples {
    public static let calendar: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Istanbul") ?? .gmt
        return calendar
    }()

    public static let now: Date = calendar.date(from: DateComponents(year: 2027, month: 1, day: 2, hour: 7, minute: 32)) ?? .now

    private static func ago(seconds: TimeInterval) -> Date { now.addingTimeInterval(-seconds) }

    private static let travelGroupID = UUID(uuidString: "11111111-1111-1111-1111-111111111111") ?? UUID()
    private static let homeGroupID = UUID(uuidString: "22222222-2222-2222-2222-222222222222") ?? UUID()
    private static let workGroupID = UUID(uuidString: "33333333-3333-3333-3333-333333333333") ?? UUID()

    public static var full: ChatListState {
        let groups = [
            ChatGroup(id: workGroupID, name: said("İş ve Faturalar", "Work & Bills"), glyph: .calendar, tint: .green, isOpen: false),
            ChatGroup(id: travelGroupID, name: said("Hafta Sonu Gezisi", "Weekend Trip"), glyph: .place, tint: .blue, isOpen: true),
            ChatGroup(id: homeGroupID, name: said("Ev İşleri", "Home"), glyph: .house, tint: .amber, isOpen: false),
        ]
        let rows = [
            // Under way: stands only in "Sürüyor", with its group's small tinted sign before the time
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0001-0001-0001-000000000001") ?? UUID(),
                title: said("Kütüphane üyeliği", "Library membership"),
                standing: .asking(since: ago(seconds: 185)),
                line: said("Üyeliği senin yenilemen gerekiyor", "You have to renew the membership"),
                group: nil,
                at: ago(seconds: 185)
            ),
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0001-0001-0001-000000000002") ?? UUID(),
                title: said("Fatura tarihlerini takvime yaz", "Add bill dates to calendar"),
                standing: .usingPhone(since: ago(seconds: 40)),
                line: said("Mail'de 3. fatura okunuyor", "Reading the 3rd bill in Mail"),
                group: workGroupID,
                at: ago(seconds: 40)
            ),
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0001-0001-0001-000000000003") ?? UUID(),
                title: said("Hafta sonu oteli", "Weekend hotel"),
                standing: .working(.searching, since: ago(seconds: 25)),
                line: said("3 yardımcı internette arıyor", "3 helpers searching the web"),
                group: travelGroupID,
                at: ago(seconds: 25)
            ),
            // Finished rows in open travel group (tree rail)
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0002-0001-0001-000000000001") ?? UUID(),
                title: said("Tren saatlerini kontrol et", "Check train times"),
                standing: .done,
                line: said("08.15 ve 10.40 seferlerinde yer var.", "Seats open on the 8:15 and 10:40 trains."),
                group: travelGroupID,
                at: ago(seconds: 3_600)
            ),
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0002-0001-0001-000000000002") ?? UUID(),
                title: said("Müze biletleri açık mı?", "Are museum tickets open?"),
                standing: .done,
                line: said("Cumartesi sabahı için 14 €.", "€14 for Saturday morning."),
                group: travelGroupID,
                at: ago(seconds: 90_000)
            ),
            // Finished rows in closed groups
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0003-0001-0001-000000000001") ?? UUID(),
                title: said("Elektrik faturasını kaydet", "Save electricity bill"),
                standing: .done,
                line: said("PDF klasöre eklendi.", "PDF saved to the folder."),
                group: workGroupID,
                at: ago(seconds: 100_000)
            ),
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0004-0001-0001-000000000001") ?? UUID(),
                title: said("Kahve filtresi siparişi", "Order coffee filters"),
                standing: .done,
                line: said("Sepete eklendi.", "Added to cart."),
                group: homeGroupID,
                at: ago(seconds: 180_000)
            ),
            // Ungrouped Today
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0005-0001-0001-000000000001") ?? UUID(),
                title: said("Yarın şemsiye gerekir mi?", "Will I need an umbrella tomorrow?"),
                standing: .done,
                line: said("Gerekmez, yağmur akşam başlıyor.", "Not needed, rain starts in the evening."),
                group: nil,
                at: ago(seconds: 1_200)
            ),
            // Ungrouped Older (> 7 days)
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0008-0001-0001-000000000001") ?? UUID(),
                title: said("Aralık faturalarını topla", "Collect December bills"),
                standing: .done,
                line: said("4 fatura bulundu.", "4 bills found."),
                group: nil,
                at: ago(seconds: 86_400 * 14)
            ),
            ChatRow(
                id: UUID(uuidString: "aaaaaaaa-0008-0001-0001-000000000002") ?? UUID(),
                title: said("Kış lastiği randevusu", "Winter tire appointment"),
                standing: .done,
                line: said("Takvime eklendi.", "Added to calendar."),
                group: nil,
                at: ago(seconds: 86_400 * 22)
            ),
        ]
        return ChatListState(rows: rows, groups: groups, notices: [], needsPermission: false, search: nil, isOlderOpen: false, now: now)
    }

    public static var searching: ChatListState {
        var state = full
        state.search = said("fatura", "bill")
        return state
    }

    public static var empty: ChatListState {
        ChatListState(rows: [], groups: [], notices: [.noMac], needsPermission: false, search: nil, isOlderOpen: false, now: now)
    }

    public static var groupDraft: GroupDraft {
        GroupDraft(name: said("Hafta Sonu Gezisi", "Weekend Trip"), glyph: .place, tint: .blue)
    }

    private static var sampleProviders: [BrainProvider] {
        [
            BrainProvider(
                id: "claude",
                name: "Claude",
                access: .ready,
                models: [
                    BrainChoice(id: "claude-opus-5-6", providerID: "claude", name: "Claude Opus 5.6", note: nil, isRecommended: false, efforts: [.low, .medium, .high, .max]),
                    BrainChoice(id: "claude-sonnet-5-6", providerID: "claude", name: "Claude Sonnet 5.6", note: nil, isRecommended: true, efforts: [.low, .medium, .high]),
                ]
            ),
            BrainProvider(
                id: "openai",
                name: "OpenAI",
                access: .ready,
                models: [
                    BrainChoice(id: "gpt-6.3", providerID: "openai", name: "GPT-6.3", note: nil, isRecommended: false, efforts: [.low, .medium, .high, .xhigh]),
                ]
            ),
            BrainProvider(
                id: "gemini",
                name: "Gemini",
                access: .ready,
                models: [
                    BrainChoice(id: "gemini-4-neon", providerID: "gemini", name: "Gemini 4 Neon", note: nil, isRecommended: false, efforts: [.low, .medium, .high]),
                ]
            ),
            BrainProvider(
                id: "ollama",
                name: "Ollama",
                access: .ready,
                models: [
                    BrainChoice(id: "qwen4", providerID: "ollama", name: "Qwen 4", note: said("Mac'inde ücretsiz", "Free on your Mac"), isRecommended: false, efforts: []),
                ]
            ),
            BrainProvider(id: "openrouter", name: "OpenRouter", access: .needsKey, models: []),
            BrainProvider(id: "xai", name: "xAI", access: .needsKey, models: []),
        ]
    }

    private static var sampleFavorites: Set<BrainModelKey> {
        [
            BrainModelKey(providerID: "openai", modelID: "gpt-6.3"),
            BrainModelKey(providerID: "claude", modelID: "claude-opus-5-6"),
            BrainModelKey(providerID: "claude", modelID: "claude-sonnet-5-6"),
            BrainModelKey(providerID: "gemini", modelID: "gemini-4-neon"),
            BrainModelKey(providerID: "ollama", modelID: "qwen4"),
        ]
    }

    public static var modelsFavorites: BrainSheetState {
        BrainSheetState(
            providers: sampleProviders,
            selected: BrainModelKey(providerID: "claude", modelID: "claude-opus-5-6"),
            favorites: sampleFavorites,
            rail: .favorites,
            search: "",
            effort: .max,
            trust: .full,
            fullTrustEnd: said("bitiş 14.30", "until 2:30 PM"),
            alone: .switchable(.on)
        )
    }

    public static var modelsProvider: BrainSheetState {
        BrainSheetState(
            providers: sampleProviders,
            selected: BrainModelKey(providerID: "claude", modelID: "claude-sonnet-5-6"),
            favorites: sampleFavorites,
            rail: .provider("claude"),
            search: "",
            effort: .medium,
            trust: .smart,
            fullTrustEnd: nil,
            alone: .switchable(.off)
        )
    }

    public static var modelsWithoutMac: BrainSheetState {
        BrainSheetState(
            providers: sampleProviders,
            selected: BrainModelKey(providerID: "ollama", modelID: "qwen4"),
            favorites: sampleFavorites,
            rail: .provider("ollama"),
            search: "",
            effort: nil,
            trust: .ask,
            fullTrustEnd: nil,
            alone: .locked(said("Önce kendi anahtarını ekle ve telefonla eşleş.", "Add your own key and pair with this phone first."))
        )
    }

    public static var modelsSearch: BrainSheetState {
        var state = modelsFavorites
        state.search = "sonnet"
        return state
    }
}
