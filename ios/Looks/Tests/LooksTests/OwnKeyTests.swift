@testable import Looks
import Testing

@Suite("The page Kendi anahtarın")
struct OwnKeyTests {
    private static let anthropic = KeyHouse(id: "claude_key", name: "Claude", company: "Anthropic", toCompany: "Anthropic'e", console: "Claude Console", isClaude: true)
    private static let xai = KeyHouse(id: "xai", name: "xAI", company: "xAI", toCompany: "xAI'ye", console: "xAI Console", isClaude: false)

    private func state(hasKey: Bool = true, isBusy: Bool = false, trouble: OwnKeyState.Trouble? = nil, usedToday: Int? = 42, house: KeyHouse = Self.anthropic, model: String? = "claude-sonnet-5-6") -> OwnKeyState {
        OwnKeyState(houses: [Self.anthropic, Self.xai], house: house, model: model.map { BrainModel(id: $0, name: $0) }, efforts: [], effort: nil, hasKey: hasKey, isBusy: isBusy, trouble: trouble, usedToday: usedToday, requestLimit: 25, dayLimit: 250)
    }

    @Test("money is whole cents, shown with a comma", arguments: [
        (0, "0,00 $"), (3, "0,03 $"), (42, "0,42 $"), (250, "2,50 $"), (1_000, "10,00 $"), (123_456, "1.234,56 $"), (-42, "-0,42 $"),
    ])
    func money(cents: Int, shown: String) {
        #expect(OwnKeyState.money(cents) == shown)
    }

    @Test("the steps rise, and reaching one ends the request without undoing what was done")
    func steps() {
        #expect(OwnKeyLimits.request == OwnKeyLimits.request.sorted())
        #expect(OwnKeyLimits.day == OwnKeyLimits.day.sorted())
        #expect(state(hasKey: false).limitsNote == "Sınıra ulaşan istek orada biter; o ana kadar yapılanlar yapılmış kalır.")
    }

    @Test("without a key the page says what it is for, what it costs, and where it lies")
    func withoutKey() {
        let page = state(hasKey: false)
        #expect(page.promise == "Anahtarın olursa Mac olmadan da kendi kendine düşünürüm.")
        #expect(page.cost == "Kullandıkça Anthropic hesabından ödersin.")
        #expect(page.keyPlace == "Anahtar yalnızca bu telefonda durur. Yazdığını bir daha göstermem.")
        #expect(!page.isWorking)
        #expect(page.consoleLine == "Anahtar Claude Console sayfasında yapılır.")
    }

    @Test("with a key the page says whether it works and what today has cost")
    func withKey() {
        #expect(state().isWorking)
        #expect(state().standing == "Anahtarın çalışıyor")
        #expect(state().usedWords == "Bugün 0,42 $ kullandın, sınır 2,50 $")
        #expect(state().troubleWords == nil)
    }

    @Test("every trouble says what the owner can do, and none promises thinking that is not there", arguments: [
        (OwnKeyState.Trouble.refused, "Anahtar kabul edilmedi", "Anthropic bu anahtarı kabul etmedi. Anahtarı silip yenisini yaz."),
        (.noCredit, "Kullanılabilir bakiye yok", "Anthropic hesabında kullanılabilir bakiye yok. Sağlayıcının sayfasından bakiyene bak."),
        (.dayLimit, "Düşünme sınırı", "Düşünme isteyen işleri şimdi yapamıyorum; düşünmeden olanları yine yaparım. Sınırı aşağıdan büyütebilirsin."),
        (.offline, "Sağlayıcıya ulaşılamıyor", "Sağlayıcıya ulaşamadım, sebebi bende de görünmüyor. İnternet bağlantına bakıp yeniden dene."),
    ])
    func troubles(trouble: OwnKeyState.Trouble, standing: String, words: String) {
        let page = state(trouble: trouble)
        #expect(!page.isWorking)
        #expect(page.standing == standing)
        #expect(page.troubleWords == words)
    }

    @Test("a refused key that was never kept still says so, and asks for the right one")
    func refusedTyped() {
        let page = state(hasKey: false, trouble: .refused, usedToday: 0)
        #expect(!page.isWorking)
        #expect(page.standing == "Anahtar kabul edilmedi")
        #expect(page.troubleWords == "Anthropic bu anahtarı kabul etmedi. Doğrusunu yazıp yeniden dene.")
        #expect(state(hasKey: false, usedToday: 0).standing == "Anahtar yok")
    }

    @Test("while something with a kept key is in flight the page does not say it works")
    func busyKept() {
        let page = state(isBusy: true)
        #expect(!page.isWorking)
        #expect(page.standing == "Anahtar kontrol ediliyor")
    }

    @Test("without a model nobody thinks, and what cannot be reckoned is not shown as nothing")
    func missing() {
        #expect(!state(model: nil).isWorking && state(model: nil).standing == "Bir model seç")
        #expect(state(usedToday: nil).usedWords.contains("okuyamıyorum"))
        #expect(state(trouble: .other("xAI şu an yanıt vermiyor.")).troubleWords == "xAI şu an yanıt vermiyor.")
    }

    @Test("another provider is named wherever Anthropic would be, and what is different with it is said")
    func another() {
        let page = state(hasKey: false, trouble: .refused, house: Self.xai)
        let words = [page.cost, page.consoleLine, page.troubleWords ?? ""] + page.facts.map(\.text)
        #expect(!words.contains { $0.contains("Anthropic") || $0.contains("Claude Console") })
        #expect(page.facts.count == 3 && page.facts.contains { $0.text.contains("sana sorarım") })
    }

    @Test("what goes where is said straight, and never by way of the Mac")
    func facts() {
        let facts = state().facts
        #expect(facts.map(\.text) == ["Söylediklerin, okuduğum sayfalar ve gerekirse ekranın görüntüsü telefondan doğrudan Anthropic'e gider. Parola ve kart göndermem, kodu yalnızca sen istersen."])
        #expect(!facts.contains { $0.text.contains("Mac") })
    }
}
