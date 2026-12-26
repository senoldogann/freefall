import Foundation
import Looks

/// Invented moments of the app, one for every phase. All names and texts are made up.
public enum Samples {
    public static let level = 0.55
    /// A moment in which nothing that circles points straight up.
    public static let time = 1000.3

    public static func home(_ phase: Phase) -> HomeState {
        let notices: [Notice] = switch phase {
        case .idle: [.noMac]
        case .working: [.fullTrust(end: "bitiş 14:30")]
        default: []
        }
        return HomeState(flight: flight(phase), notices: notices, needsPermission: false, past: phase == .landed || phase == .failed ? past : [])
    }

    /// The first start: nothing is allowed, nothing is connected, nothing was asked.
    public static let firstStart = HomeState(flight: flight(.idle), notices: [.noMac], needsPermission: true, past: [])

    /// As the app is opened most of the time: connected, and used before.
    public static let used = HomeState(flight: flight(.idle), notices: [], needsPermission: false, past: past)

    /// Everything at once, and an answer that takes many lines. It has to be read by scrolling, not cut off.
    public static let crowded = HomeState(
        flight: Flight(
            phase: .landed, altitude: 0, heard: "Bugün neler var, akşam hava nasıl olacak ve yarın için alarmım kurulu mu?",
            status: "Üç randevun var: 09.30'da diş hekimi, 13.00'te Elif'le öğle yemeği, 17.45'te veli toplantısı. Akşam yağmur bekleniyor, eve dönerken trafik yoğun olabilir. Yarın sabah için alarmın 07.00'ye kurulu.",
            inquiry: nil
        ),
        notices: [.warning(ending), .fullTrust(end: "sen bitirene kadar")], needsPermission: true, past: past
    )

    /// A request of several steps that waits for the owner, with every state a step can have.
    public static func job(_ phase: Phase) -> HomeState {
        var state = home(phase)
        state.notices = []
        state.flight.heard = "Yarınki yemeğe gelen herkese iptal yaz ve rezervasyonu sil"
        state.flight.altitude = 0.5
        if phase == .working { state.flight.status = "3/7 · WhatsApp" }
        state.steps = [
            JobStep(title: "Takvimdeki yemeğe kimler geliyor", state: .done),
            JobStep(title: "Ali'ye yarınki yemeğin iptal olduğunu, başka bir gün haber vereceğimi yaz", state: .running),
            JobStep(title: "Ayşe'ye yemeğin iptal olduğunu yaz", state: .parked),
            JobStep(title: "Mehmet'e yemeğin iptal olduğunu yaz", state: .waiting),
            JobStep(title: "Restorandaki rezervasyonu sil", state: .failed),
            JobStep(title: "Yemeği takvimden sil", state: .unsure),
            JobStep(title: "İptal olduğunu not et", state: .skipped),
        ]
        return state
    }

    /// As the Mac says it (mac/src/core/account.rs).
    public static let ending = "Mac'indeki Claude oturumunun son günü 1 Ocak. Yenilemek için Mac'te Terminal'i açıp claude auth login yaz."

    public static func flight(_ phase: Phase) -> Flight {
        switch phase {
        case .idle: Flight(phase: phase, altitude: 0, heard: "", status: "", inquiry: nil)
        case .listening: Flight(phase: phase, altitude: 1, heard: "Yarın sabah yediye alarm kur ve", status: "", inquiry: nil)
        case .working: Flight(phase: phase, altitude: 0.43, heard: "Ali'ye geliyorum yaz", status: "WhatsApp açılıyor", inquiry: nil)
        case .asking: Flight(phase: phase, altitude: 0.2, heard: "Ali'ye geliyorum yaz", status: inquiry.question, inquiry: inquiry)
        case .landed: Flight(phase: phase, altitude: 0, heard: "Yarın hava nasıl olacak?", status: "Yarın Oulu'da kar var. En yüksek 2°, en düşük -1°.", inquiry: nil)
        case .failed: Flight(phase: phase, altitude: 0.5, heard: "Netflix'i aç", status: "Mac'ine ulaşamıyorum. Uyuyor ya da başka bir ağda olabilir.", inquiry: nil)
        }
    }

    public static func island(_ phase: Phase, _ outfit: Outfit) -> IslandState {
        let flight = flight(phase)
        let text = phase == .listening ? flight.heard : flight.status
        return IslandState(phase: phase, text: text, altitude: flight.altitude, inquiry: flight.inquiry, outfit: outfit, doing: phase == .working ? .searching : nil)
    }

    public static let inquiry = Inquiry(
        question: "Göndereyim mi?", place: "Ali, WhatsApp",
        content: "Yarın akşam yedide sizde oluruz, gelirken bir şey getirelim mi?", yes: "Gönder"
    )

    public static let past = [
        ("Yarın sabah 7'ye alarm kur", "Alarm yarın 07.00'de çalacak.", true),
        ("Ali'ye geliyorum yaz", "Gönderildi.", true),
        ("Netflix'i aç", "Mac'ine ulaşamadım.", false),
        ("saat kaç", "Saat 14.05.", true),
    ].map { PastRequest(id: UUID(), request: $0.0, result: $0.1, hasWorked: $0.2) }
}
