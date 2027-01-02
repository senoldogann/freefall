#if DEBUG
import Looks
import OSLog
import SwiftUI

/// A chat that plays by itself, as a model and the phone would fill it: to look at how words, steps and a question come in, and to count the frames that were late.
/// `-page page:chat`, or the same from a rehearsal. Nothing of it is kept.
struct RehearsedChat: View {
    /// Or it stands there as it is at the end.
    let plays: Bool
    @State private var state = ChatState(id: UUID(), title: localized("Yeni sohbet"), standing: .new, entries: [])
    @State private var live = LiveText()
    @State private var draft = ""
    @State private var meter = FrameMeter()
    @State private var pictures: [ChatPicture.ID: Data] = [:]
    private let trust = "14.30"

    var body: some View {
        ChatScreen(
            state: state, live: live,
            last: .plain,
            composer: ComposerState(thinker: .init(name: "Sonnet 5.6", effort: nil), fullTrust: trust, tray: AttachmentTray(items: []), others: .init(underWay: 2, asking: 0), listensOn: false),
            draft: $draft, flight: Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil), level: { 0 }, actions: actions
        )
        .task { if plays { await play() } else { stand() } }
    }

    private var actions: ChatActions {
        ChatActions(
            back: {}, manage: { _ in }, openSteps: {}, send: { draft = "" }, stop: {}, talk: {}, answer: { _ in }, attach: { _ in }, openVault: {}, chooseThinker: {}, endFullTrust: {}, openOthers: {},
            copy: { _ in }, readAloud: { _ in }, hush: {}, showOnMap: {},
            picture: { [pictures] in pictures[$0.id] }
        )
    }

    private func stand() {
        let steps = [("Notlar açılıyor", Doing.opening, nil), ("Sayfa okunuyor", .reading, draw("Notlar, Liste")), ("Hafta okunuyor", .reading, draw("Takvim, Hafta"))].map { ChatStep(text: $0.0, doing: $0.1, state: .done, picture: $0.2) }
        for kind in [.said("Bu ayki okuma planımı kur, eksik ne varsa tamamla.", []), .steps(steps), .told(Self.answer)] as [ChatEntry.Kind] { add(kind) }
        (state.title, state.standing) = ("Bu ayki okuma planı", .done)
    }

    private func play() async {
        do {
            try await Task.sleep(for: .seconds(2))
            try await type("Bu ayki okuma planımı kur, eksik ne varsa tamamla.")
            add(.said(draft, []))
            draft = ""
            (state.title, state.standing) = ("Bu ayki okuma planı", .working(.searching, since: .now))
            try await step("İnternette yeni baskılara bakılıyor", .searching, 1_400)
            state.standing = .usingPhone(since: .now)
            try await step("Notlar açılıyor", .opening, 700)
            try await step("Sayfa okunuyor", .reading, 900, picture: "Notlar, Liste")
            try await step("Takvim açılıyor", .opening, 700)
            try await step("Hafta okunuyor", .reading, 900, picture: "Takvim, Hafta")
            endSteps()
            meter.start()
            try await write(Self.answer)
            tell(meter.stop(), of: "an answer of \(Self.answer.count) letters")
            try await step("Takvime yazılıyor", .writing, 1_200)
            endSteps()
            state.question = Inquiry(question: "Kütüphaneden ayırtayım mı?", place: "Kütüphane, Listem", content: "Dört kitap, şubeden teslim", yes: "Ayırt", no: "Vazgeç")
            state.standing = .asking(since: .now)
            try await Task.sleep(for: .seconds(3))
            try await type("Yalnız ilk ikisini ayırt")
            let question = state.question
            (state.question, state.standing) = (nil, .usingPhone(since: .now))
            if let question { add(.asked(question, .words(draft))) }
            draft = ""
            try await step("Liste kısaltılıyor", .pressing, 1_200)
            endSteps()
            try await write("Tamam, yalnız ilk iki kitabı ayırttım. Planın bu ay için hazır.")
            (state.standing, state.hasPicture) = (.done, true)
        } catch {}
    }

    private func type(_ words: String) async throws {
        for letter in words {
            draft.append(letter)
            try await Task.sleep(for: .milliseconds(38))
        }
        try await Task.sleep(for: .milliseconds(500))
    }

    /// In pieces of some letters, now and then with a pause, as they come from a model.
    private func write(_ answer: String) async throws {
        var (at, count) = (answer.startIndex, 0)
        while at < answer.endIndex {
            let size = [7, 19, 4, 31, 12, 3, 24][count % 7]
            at = answer.index(at, offsetBy: size, limitedBy: answer.endIndex) ?? answer.endIndex
            live.write(String(answer[..<at]))
            count += 1
            try await Task.sleep(for: .milliseconds(count % 23 == 0 ? 420 : 55))
        }
        state.entries.append(ChatEntry(id: live.entry, at: .now, kind: .told(answer)))
        live.clear()
        try await Task.sleep(for: .milliseconds(700))
    }

    private func step(_ text: String, _ doing: Doing, _ milliseconds: Int, picture name: String? = nil) async throws {
        var steps: [ChatStep] = []
        let goesOn = if case let .steps(before)? = state.entries.last?.kind { (steps = before, true).1 } else { false }
        for at in steps.indices { steps[at].state = .done }
        steps.append(ChatStep(text: text, doing: doing, state: .running, picture: name.map(draw)))
        if goesOn { state.entries[state.entries.count - 1].kind = .steps(steps) } else { add(.steps(steps)) }
        try await Task.sleep(for: .milliseconds(milliseconds))
    }

    private func endSteps() {
        guard case var .steps(steps)? = state.entries.last?.kind else { return }
        for at in steps.indices { steps[at].state = .done }
        state.entries[state.entries.count - 1].kind = .steps(steps)
    }

    private func add(_ kind: ChatEntry.Kind) { state.entries.append(ChatEntry(at: .now, kind: kind)) }

    /// For the log of a Mac that is connected, and for that of iOS. Nothing of a request is in it.
    private func tell(_ report: String, of what: String) {
        Assistant.shared.link.send(.note("\(what): \(report)"))
        Self.log(report, of: what)
    }

    private static func log(_ report: String, of what: String) {
        Logger(subsystem: "dev.freefall.app", category: "frames").notice("\(what, privacy: .public): \(report, privacy: .public)")
    }

    /// A page that stands for what the agent has looked at.
    private func draw(_ name: String) -> ChatPicture {
        let size = CGSize(width: 390, height: 844)
        let jpeg = UIGraphicsImageRenderer(size: size).jpegData(withCompressionQuality: 0.8) { page in
            UIColor(white: 0.96, alpha: 1).setFill()
            page.fill(CGRect(origin: .zero, size: size))
            (name as NSString).draw(at: CGPoint(x: 28, y: 76), withAttributes: [.font: UIFont.systemFont(ofSize: 30, weight: .bold), .foregroundColor: UIColor.black])
            for line in 0..<9 {
                UIColor(white: 1, alpha: 1).setFill()
                UIBezierPath(roundedRect: CGRect(x: 20, y: 140 + line * 74, width: 350, height: 62), cornerRadius: 14).fill()
                UIColor(hue: Double(line) / 9, saturation: 0.5, brightness: 0.85, alpha: 1).setFill()
                UIBezierPath(ovalIn: CGRect(x: 36, y: 156 + line * 74, width: 30, height: 30)).fill()
                UIColor(white: 0.78, alpha: 1).setFill()
                UIBezierPath(roundedRect: CGRect(x: 84, y: 158 + line * 74, width: 130 + (line * 37) % 120, height: 10), cornerRadius: 5).fill()
                UIBezierPath(roundedRect: CGRect(x: 84, y: 176 + line * 74, width: 90 + (line * 53) % 90, height: 8), cornerRadius: 4).fill()
            }
        }
        let picture = ChatPicture(name: name, width: 390, height: 844)
        pictures[picture.id] = jpeg
        return picture
    }

    /// Tells every second how the frames came, as long as the app runs: to scroll by hand meanwhile.
    static func watchFrames() {
        Task {
            let meter = FrameMeter()
            while true {
                meter.start()
                try? await Task.sleep(for: .seconds(1))
                log(meter.stop(), of: "a second")
            }
        }
    }

    /// As many invented chats as are ever kept, and the newest of them longer than hardly any will be. They stay, so only for a simulator: `-page many`.
    static func fill(_ chats: Chats) {
        for number in 0..<Chats.most {
            let request = UUID().uuidString, at = Date.now.addingTimeInterval(-3_600 * Double(Chats.most - number))
            chats.begin(request, said: "Deneme \(number): kitap listesini düzenle ve eksikleri tamamla", pictures: [], in: UUID(), at: at)
            chats.ended(request, "Liste hazır, \(number % 7 + 1) kitap eksikti.", hasWorked: number % 9 != 4)
        }
        let long = UUID()
        for number in 0..<50 {
            let request = UUID().uuidString
            chats.begin(request, said: "Planın \(number + 1). haftasını kur", pictures: [], in: long, at: .now)
            for (text, doing) in [("Notlar açılıyor", Doing.opening), ("Sayfa okunuyor", .reading)] { chats.working(request, text, doing) }
            chats.ended(request, number % 5 == 4 ? answer : "\(number + 1). hafta hazır: **üç kitap**, biri kısa.", hasWorked: true)
        }
    }

    /// About 2,500 letters with everything that an answer may hold.
    private static let answer = """
    Planın hazır. Ayda dört kitap yeterli; ikisi kısa, biri resimli, biri de uzun bir roman. Notlarındaki on iki kitaptan bu aya uyanları seçtim ve takvimindeki boş saatlere yerleştirdim.

    ## Bu hafta

    - **Pazartesi 21.00:** Kısa bir öykü. Tek oturuşta bitsin diye en kısasını aldım.
    - **Çarşamba 12.30:** Resimli kitap. Notlarındaki üç baskıdan ikincisi en okunur olanı.
    - **Perşembe 18.00:** Uzun roman. Geçen ay yarıda bıraktığın yerden başlıyor, üçe böldüm, başına bir özet koydum.
    - **Cumartesi 11.00:** Kısa deneme. Haftanın notları ve gelecek haftanın kitabı.

    ## Saatleri neye göre seçtim

    Takviminde o gün toplantı olmayan saatleri aldım. Salı ve cuma dolu olduğu için boş bıraktım. Perşembe akşamı daha uzun bir bölüme zaman kalıyor; **18.00** seçmemin nedeni bu.

    | Gün | Tür | Süre |
    |---|---|---|
    | Pazartesi | Öykü | 30 dk |
    | Çarşamba | Resimli | 25 dk |
    | Perşembe | Roman | 60 dk |
    | Cumartesi | Deneme | 15 dk |

    ## Eksik olanlar

    1. Çarşamba kitabı için kütüphanede sıra var. Üç seçenek yazdım, notun sonunda duruyor.
    2. Romanda kaldığın sayfa yazmıyordu. Eski notlarından buldum, istersen düzelt.
    3. Cumartesi notlarını perşembe bölümü bitince yazabilirim; şimdi yazarsam eksik kalır.

    ## Bundan sonrası

    Her okumadan bir saat önce sana hatırlatırım. Ayırtmadan önce listeyi gösteririm, sen onaylamadan hiçbir kitap ayırtılmaz. Bir günü kaçırırsan planı kaydırmam; o haftayı üç okumayla bitiririm ve gelecek haftaya taşımam. Böylece liste birikmez.

    İki hafta sonra hangi saatte daha çok okuduğuna birlikte bakalım. O zaman saatleri değiştirmek kolay olur, çünkü her okumanın yanında türünü ve saatini tuttuğum kısa bir kayıt var. Değiştirmek istediğin bir şey varsa şimdi söyle, takvime ona göre yazayım.
    """
}

/// Tells the log of the Mac how the frames came while an answer was written: in the hand of its owner, which no simulator shows. Not a word of it is told.
struct FrameCount: View {
    let live: LiveText
    @State private var meter = FrameMeter()

    var body: some View {
        Color.clear.onChange(of: live.isWriting, initial: true) { _, isWriting in
            if isWriting { meter.start() } else if meter.isCounting { Assistant.shared.link.send(.note("frames of an answer: \(meter.stop())")) }
        }
        .onDisappear { if meter.isCounting { _ = meter.stop() } }
    }
}

/// Counts the frames that came later than they should have.
@MainActor
final class FrameMeter: NSObject {
    private var screen: CADisplayLink?
    private var last: CFTimeInterval?
    private var times: [Double] = []

    var isCounting: Bool { screen != nil }

    func start() {
        (times, last) = ([], nil)
        let screen = CADisplayLink(target: self, selector: #selector(tick))
        screen.add(to: .main, forMode: .common)
        self.screen = screen
    }

    @objc private func tick(_ screen: CADisplayLink) {
        if let last { times.append((screen.timestamp - last) * 1_000) }
        last = screen.timestamp
    }

    /// "1480 frames, median 8.3 ms, 99 of 100 within 8.4 ms, worst 25.0 ms, 3 later than 20 ms".
    func stop() -> String {
        screen?.invalidate()
        screen = nil
        guard !times.isEmpty else { return "no frames" }
        let sorted = times.sorted(), at = { (part: Double) in sorted[min(Int(Double(sorted.count) * part), sorted.count - 1)].formatted(.number.precision(.fractionLength(1)).locale(Locale(identifier: "en"))) }
        var passed = 0.0, late: [String] = []
        for time in times {
            if time > 20 { late.append("\(Int(time)) at \(Int(passed))") }
            passed += time
        }
        return "\(times.count) frames, median \(at(0.5)) ms, 99 of 100 within \(at(0.99)) ms, worst \(at(1)) ms, \(late.count) later than 20 ms: \(late.joined(separator: ", "))"
    }
}
#endif
