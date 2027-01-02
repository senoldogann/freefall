#if os(macOS)
import Foundation
import Looks
import SwiftUI

/// Invented chats, one for every state that the page of a chat can have. All names and texts are made up.
@MainActor
public enum ChatSamples {
    @MainActor
    public struct Sample {
        public let name: String
        let state: ChatState
        let writing: String
        let composer: ComposerState
        let draft: String
        let flight: Flight
        let unfolded: Set<ChatEntry.ID>
        /// Those that are to be seen in it. Their bytes are nobody's: whoever draws the sample puts something in their place.
        public var pictures: [ChatPicture] {
            state.entries.flatMap { entry -> [ChatPicture] in
                switch entry.kind {
                case let .said(_, pictures): pictures
                case let .steps(steps): steps.compactMap(\.picture)
                case .told, .failed, .asked, .note: []
                }
            }
        }

        public var screen: some View {
            let live = LiveText()
            if !writing.isEmpty { live.write(writing) }
            return Group {
                if unfolded.isEmpty {
                    ChatScreen(state: state, live: live, last: .plain, composer: composer, draft: .constant(draft), flight: flight, level: { Samples.level }, actions: .none)
                } else {
                    ChatScreen(unfolded: unfolded, state: state, composer: composer, flight: flight)
                }
            }
        }
    }

    private static let started = Date(timeIntervalSinceNow: -22.5)

    private static func entry(_ kind: ChatEntry.Kind) -> ChatEntry { ChatEntry(at: started, kind: kind) }

    private static func step(_ turkish: String, _ english: String, _ doing: Doing, _ state: ChatStep.State, _ picture: ChatPicture?) -> ChatStep {
        ChatStep(text: said(turkish, english), doing: doing, state: state, picture: picture)
    }

    private static var composer: ComposerState {
        ComposerState(thinker: .init(name: "Opus 5.6", effort: said("Yüksek", "High")), fullTrust: nil, tray: AttachmentTray(items: []), others: .none, listensOn: false)
    }

    private static var trusted: ComposerState {
        var composer = composer
        composer.fullTrust = said("07.56", "7:56 AM")
        return composer
    }

    private static let idle = Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil)

    private static func picture(_ turkish: String, _ english: String) -> ChatPicture { ChatPicture(name: said(turkish, english), width: 880, height: 1912) }

    private static var request: ChatEntry {
        entry(.said(said("Bu yıl okumak istediğim kitapları kütüphanede bul, ayırt ve bir okuma planı kur.", "Find the books I want to read this year at the library, reserve them and make a reading plan."), []))
    }

    private static var steps: [ChatStep] { [
        step("İnternette yeni baskılar aranıyor", "Looking up the new editions", .searching, .done, nil),
        step("Kütüphane açılıyor", "Opening Library", .opening, .done, nil),
        step("Liste okunuyor", "Reading the list", .reading, .done, picture("Kütüphane, Listem", "Library, My list")),
        step("Ayır düğmesine basılıyor", "Pressing Reserve", .pressing, .failed, nil),
        step("Üyelik sayfası okunuyor", "Reading the membership page", .reading, .done, picture("Kütüphane, Üyelik", "Library, Membership")),
        step("Notlar açılıyor", "Opening Notes", .opening, .done, nil),
    ] }

    private static var found: String {
        said("Listene baktım. On iki kitabın dokuzu rafta, iki şey eksik:\n\n- Üyeliğin yenilenmesi\n- Üç kitap için sıra\n\nÖnce okuma planını kuruyorum.", "I looked at your list. Nine of the twelve books are on the shelf, two things are missing:\n\n- A renewed membership\n- A place in line for three books\n\nI'm setting up the reading plan first.")
    }

    public static let membership = Inquiry(
        question: said("Üyeliği senin yenilemen gerekiyor", "You have to renew the membership yourself"), place: said("Kütüphane, Üyelik", "Library, Membership"),
        content: said("Kitap ayırmak için geçerli üyelik gerekiyor. Yenilemek istemezsen ne yapayım, yaz.", "Books can only be reserved with a valid membership. If you don't want to renew it, write what I should do."), yes: said("Yeniledim, devam et", "Renewed, go on"), no: said("İşi durdur", "Stop the job")
    )

    public static var longAnswer: String { said("""
    Üç yol var, en kolayı **şubeden teslim almak**. Hepsi için önce üyeliğinin *geçerli* olması gerekiyor.

    ## Gerekenler
    1. Geçerli üyelik
    2. En çok sekiz ödünç kitap
    3. Gecikmiş kitap olmaması
       - Bugün geri verdiklerin sayılmıyor

    ## Karşılaştırma
    | Yol | Süre | Ücret |
    |---|---|---|
    | Şubeden | 2 gün | ücretsiz |
    | Postayla | 5 gün | 3,90 € |
    | E-kitap | hemen | ücretsiz |

    Bu sayıları `Üyelik` sayfasından okudum:

    ```
    ödünç  5 / 8
    sırada 3 / 10
    ```

    Ayda bir kitap yeter. İlk üç ayı hazırladım, istersen bugün ayırtırım.
    """, """
    There are three ways, and the easiest is **to collect them at the branch**. For all of them your membership has to be *valid* first.

    ## What you need
    1. A valid membership
    2. At most eight books on loan
    3. No book that is overdue
       - What you bring back today does not count

    ## Side by side
    | Way | Time | Price |
    |---|---|---|
    | At the branch | 2 days | free |
    | By mail | 5 days | €3.90 |
    | E-book | at once | free |

    I read these numbers on the page `Membership`:

    ```
    on loan 5 / 8
    in line 3 / 10
    ```

    One book a month is enough. The first three months are ready, I can reserve them today.
    """) }

    public static var all: [Sample] {
        let title = said("Bu yılın kitapları", "This year's books")
        let chat = { (standing: ChatStanding, entries: [ChatEntry]) in ChatState(id: UUID(), title: title, standing: standing, entries: entries) }
        let sample = { (name: String, state: ChatState) in Sample(name: name, state: state, writing: "", composer: trusted, draft: "", flight: idle, unfolded: []) }
        let working = steps + [step("Okuma planı yazılıyor", "Writing the reading plan", .writing, .running, nil)]
        let folded = entry(.steps(steps)), told = entry(.told(found))

        var asking = chat(.asking(since: started), [request, folded, entry(.told(said("Okuma planın hazır. Geriye yalnız üyelik kaldı.", "Your reading plan is ready. Only the membership is left.")))])
        asking.question = membership
        // he has written "evet", and another chat waits for him, too
        var agreed = chat(.asking(since: started), asking.entries)
        (agreed.question, agreed.needsKey) = (Samples.inquiry, true)
        var busy = trusted
        busy.others = .init(underWay: 3, asking: 1)

        var helped = ChatState(
            id: UUID(), title: said("Hafta sonu oteli", "Weekend hotel"), standing: .working(.searching, since: started),
            entries: [
                entry(.said(said("Üç şehirde hafta sonu oteli karşılaştır, en uygununu takvimime yaz.", "Compare weekend hotels in three cities and put the best one in my calendar."), [])),
                entry(.told(said("Üç yardımcıya böldüm, aynı anda arıyorlar.", "I've split it between three helpers, they search at the same time."))),
                entry(.note(from: said("Roma", "Rome"), to: said("Floransa, Bologna", "Florence, Bologna"), text: said("Şehir vergisi fiyata dahil değil, ayrıca ekleyin.", "City tax is not in the price, add it."))),
            ]
        )
        helped.helpers = [
            ChatHelper(name: said("Roma", "Rome"), line: said("6 otel buldu, en uygunu 92 €", "Found 6 hotels, the best is €92"), state: .done(seconds: 10)),
            ChatHelper(name: said("Floransa", "Florence"), line: said("Fiyatları karşılaştırıyor", "Comparing prices"), state: .running(since: started)),
            ChatHelper(name: "Bologna", line: said("Sayfa açılmadı", "The page did not open"), state: .failed),
            ChatHelper(name: said("Ana ajan", "Main agent"), line: said("Üçü bitince takvime yazacak", "Writes it down when all are done"), state: .waiting),
        ]

        var new = composer
        new.others = .init(underWay: 4, asking: 1)
        var loaded = trusted
        loaded.tray = AttachmentTray(items: [.file(said("Yürüyüş rotası.pdf", "Hiking route.pdf"))])
        let empty = ChatState(id: UUID(), title: "", standing: .new, entries: [])
        let listening = Flight(phase: .listening, altitude: 1, heard: said("Hafta sonuna okuma koyma, yalnız hafta içi", "No reading on weekends, only on"), status: "", inquiry: nil)
        let six = said("Hafta sonuna okuma koyma. Hafta içi sabah dokuzda ve akşam yedide yirmişer sayfa olsun, ikisinin arasında en az sekiz saat kalsın. Planı önce bana göster, ben onaylamadan takvime yazma. Başlangıç için kısa romanlardan üç tane seç, üçü de başka yazardan olsun. Uzun olanları yaza bırak.", "No reading on weekends. On weekdays twenty pages at nine in the morning and twenty at seven in the evening, with at least eight hours between them. Show me the plan first and put nothing in my calendar before I say so. Choose three of the short novels to begin with, each by another author. Leave the long ones for the summer.")

        return [
            Sample(name: "new", state: empty, writing: "", composer: new, draft: "", flight: idle, unfolded: []),
            sample("working", chat(.usingPhone(since: started), [request, entry(.steps(working))])),
            Sample(name: "writing", state: chat(.working(.thinking, since: started), [request, folded]), writing: "\(longAnswer.prefix(330))", composer: trusted, draft: "", flight: idle, unfolded: []),
            sample("thinking", chat(.working(.thinking, since: started), [request])),
            sample("long", chat(.done, [request, folded, entry(.told(longAnswer))])),
            sample("question", asking),
            Sample(name: "needs-key", state: agreed, writing: "", composer: busy, draft: "", flight: idle, unfolded: []),
            sample("answered", chat(.usingPhone(since: started), [
                folded, entry(.asked(membership, .words(said("Yenilemeyeceğim, e-kitaplarla devam et", "I won't renew it, go on with the e-books")))),
                entry(.steps([step("E-kitaplar aranıyor", "Looking for e-books", .searching, .done, nil)])),
                entry(.told(said("Tamam, üyeliği geçtim. Dokuz kitabın altısı e-kitap olarak var.", "All right, without the membership. Six of the nine are there as e-books."))),
                entry(.asked(Samples.inquiry, .yes)), entry(.asked(Samples.inquiry, .no)), entry(.asked(Samples.inquiry, .none)),
                entry(.steps([step("Kütüphane açılıyor", "Opening Library", .opening, .running, nil)])),
            ])),
            Sample(name: "open", state: chat(.done, [request, folded, told]), writing: "", composer: trusted, draft: "", flight: idle, unfolded: [folded.id]),
            sample("pictures", chat(.done, [
                entry(.said(said("Bu odaya uyan bir masa bul", "Find a desk that fits this room"), [picture("Oda", "Room"), picture("Pencere", "Window")])), folded, told,
            ])),
            sample("helpers", helped),
            sample("failed", chat(.failed, [request, folded, entry(.failed(said("Kütüphane açılmadı, üç kez denedim. Telefonda internet yok gibi görünüyor.", "Library did not open, I tried three times. The phone seems to have no internet.")))])),
            Sample(name: "listening", state: chat(.usingPhone(since: started), [request, folded, told]), writing: "", composer: trusted, draft: "", flight: listening, unfolded: []),
            Sample(name: "six-lines", state: chat(.done, [request, told]), writing: "", composer: loaded, draft: six, flight: idle, unfolded: []),
        ]
    }

    /// Four invented screens for the README: a new chat with its stage, a chat working with steps and two pictures,
    /// an answer with a table, and a payment question card with a reply written in words below it.
    public static var story: [Sample] {
        let title = said("Bu yılın kitapları", "This year's books")
        let cleanSteps = [
            step("İnternette yeni baskılar aranıyor", "Looking up the new editions", .searching, .done, nil),
            step("Kütüphane açılıyor", "Opening Library", .opening, .done, nil),
            step("Liste okunuyor", "Reading the list", .reading, .done, picture("Kütüphane, Listem", "Library, My list")),
            step("Üyelik sayfası okunuyor", "Reading the membership page", .reading, .done, picture("Kütüphane, Üyelik", "Library, Membership")),
            step("Notlar açılıyor", "Opening Notes", .opening, .done, nil),
        ]
        let workingSteps = cleanSteps + [step("Okuma planı yazılıyor", "Writing the reading plan", .writing, .running, nil)]
        let folded = entry(.steps(cleanSteps))
        let paying = Inquiry(
            question: said("Ödeme yapayım mı?", "Should I pay?"),
            place: said("Ödeme, Safari", "Checkout, Safari"),
            content: said("12,90 € öde", "Pay €12.90"),
            yes: said("Öde", "Pay"),
            no: said("Vazgeç", "Cancel")
        )
        var asking = ChatState(
            id: UUID(), title: said("Kitap siparişi", "Book order"), standing: .asking(since: started),
            entries: [
                entry(.said(said("Üç ciltli kitabı sepete ekle ve en ucuz kargoyla sipariş et.", "Add the three hardcovers to the cart and order with the cheapest shipping."), [])),
                entry(.steps([
                    step("Kitapçı açılıyor", "Opening Bookshop", .opening, .done, nil),
                    step("Sepet sayfası okunuyor", "Reading the cart", .reading, .done, nil),
                ])),
                entry(.told(said("Üç kitap sepette. Toplam 12,90 €, hızlı kargo seçili.", "All three books are in the cart. Total is €12.90 with express shipping selected."))),
            ]
        )
        asking.question = paying
        let reply = said("Hızlı kargoyu çıkar, normal kargoyla devam et", "Skip express shipping, use standard instead")
        let plainComposer = ComposerState(thinker: .init(name: "Sonnet", effort: said("Yüksek", "High")), fullTrust: nil, tray: AttachmentTray(items: []), others: .none, listensOn: false)
        let workingEntry = entry(.steps(workingSteps))
        return [
            Sample(name: "new", state: ChatState(id: UUID(), title: "", standing: .new, entries: []), writing: "", composer: plainComposer, draft: "", flight: idle, unfolded: []),
            Sample(name: "working", state: ChatState(id: UUID(), title: title, standing: .usingPhone(since: started), entries: [request, workingEntry]), writing: "", composer: plainComposer, draft: "", flight: idle, unfolded: [workingEntry.id]),
            Sample(name: "answer", state: ChatState(id: UUID(), title: title, standing: .done, entries: [request, folded, entry(.told(longAnswer))]), writing: "", composer: plainComposer, draft: "", flight: idle, unfolded: []),
            Sample(name: "asking", state: asking, writing: "", composer: plainComposer, draft: reply, flight: idle, unfolded: []),
        ]
    }

    /// A long chat with an answer that comes in pieces, as a model sends them.
    public struct Stream {
        public let live: LiveText
        /// The whole of it after every piece.
        public let pieces: [String]
        public let screen: ChatScreen
    }

    /// `letters` is how long the answer is, and `rounds` how often he has asked before, with four entries each time.
    public static func stream(letters: Int, rounds: Int) -> Stream {
        let entries = (0..<rounds).flatMap { _ in [request, entry(.steps(steps)), entry(.told(found)), entry(.told(longAnswer))] }
        let whole = String(String(repeating: longAnswer + "\n\n", count: letters / longAnswer.count + 1).prefix(letters))
        var pieces: [String] = [], end = whole.startIndex
        // models send a few words, and now and then a whole line
        for size in Array(repeating: [18, 7, 31, 12, 64, 22, 9, 40], count: letters / 20).joined() where end < whole.endIndex {
            end = whole.index(end, offsetBy: size, limitedBy: whole.endIndex) ?? whole.endIndex
            pieces.append(String(whole[..<end]))
        }
        let live = LiveText()
        let state = ChatState(id: UUID(), title: "", standing: .working(.thinking, since: started), entries: entries)
        return Stream(live: live, pieces: pieces, screen: ChatScreen(state: state, live: live, last: .plain, composer: trusted, draft: .constant(""), flight: idle, level: { 0 }, actions: .none))
    }
}
#endif
