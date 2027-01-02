import Looks

/// What is made up is made up in the language of the picture.
func said(_ turkish: String, _ english: String) -> String { Language.now == .turkish ? turkish : english }

/// Invented moments of the app, one for every phase. All names and texts are made up.
public enum Samples {
    public static let level = 0.55
    /// A moment in which nothing that circles points straight up.
    public static let time = 1000.3

    /// As the Mac says it (mac/src/core/account.rs).
    public static var ending: String { said("Mac'indeki Claude oturumunun son günü 1 Ocak. Yenilemek için Mac'te Terminal'i açıp claude auth login yaz.", "Claude on your Mac is signed in until January 1. To renew it, type claude auth login in Terminal on your Mac.") }

    public static func flight(_ phase: Phase) -> Flight {
        switch phase {
        case .idle: Flight(phase: phase, altitude: 0, heard: "", status: "", inquiry: nil)
        case .listening: Flight(phase: phase, altitude: 1, heard: said("Yarın sabah yediye alarm kur ve", "Set an alarm for seven tomorrow and"), status: "", inquiry: nil)
        case .working: Flight(phase: phase, altitude: 0.43, heard: said("Ali'ye geliyorum yaz", "Text Tom that I'm on my way"), status: said("WhatsApp açılıyor", "Opening WhatsApp"), inquiry: nil)
        case .asking: Flight(phase: phase, altitude: 0.2, heard: said("Ali'ye geliyorum yaz", "Text Tom that I'm on my way"), status: inquiry.question, inquiry: inquiry)
        case .landed: Flight(phase: phase, altitude: 0, heard: said("Yarın hava nasıl olacak?", "What will the weather be like tomorrow?"), status: said("Yarın Oulu'da kar var. En yüksek 2°, en düşük -1°.", "It will snow in Oulu tomorrow. High 2°, low -1°."), inquiry: nil)
        case .failed: Flight(phase: phase, altitude: 0.5, heard: said("Netflix'i aç", "Open Netflix"), status: said("Mac'ine ulaşamadım, isteğini göndermedim. Bir daha söyle.", "I couldn't reach your Mac, so I didn't send your request. Tell me again."), inquiry: nil)
        }
    }

    public static func island(_ phase: Phase, _ outfit: Outfit) -> IslandState {
        let flight = flight(phase)
        let text = phase == .listening ? flight.heard : flight.status
        return IslandState(phase: phase, text: text, altitude: flight.altitude, inquiry: flight.inquiry, outfit: outfit, doing: phase == .working ? .searching : nil)
    }

    public static var inquiry: Inquiry { Inquiry(
        question: said("Göndereyim mi?", "Should I send it?"), place: said("Ali, WhatsApp", "Tom, WhatsApp"),
        content: said("Yarın akşam yedide sizde oluruz, gelirken bir şey getirelim mi?", "We'll be at your place at seven tomorrow evening. Should we bring something?"), yes: said("Gönder", "Send"), no: said("Vazgeç", "Cancel")
    ) }
}
