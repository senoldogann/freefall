import Foundation
import Looks

/// Invented moments of the app, one for every phase. All names and texts are made up.
public enum Samples {
    public static let level = 0.55
    /// A moment in which nothing that circles points straight up.
    public static let time = 1000.3

    public static func home(_ phase: Phase) -> HomeState {
        HomeState(flight: flight(phase), isMacThere: phase != .idle, needsPermission: false, past: phase == .landed || phase == .failed ? past : [])
    }

    /// The first start: nothing is allowed, nothing is connected, nothing was asked.
    public static let firstStart = HomeState(flight: flight(.idle), isMacThere: false, needsPermission: true, past: [])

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
        return IslandState(phase: phase, text: text, altitude: flight.altitude, inquiry: flight.inquiry, outfit: outfit)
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
