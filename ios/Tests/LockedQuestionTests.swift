import Foundation
import Looks
import Testing

@testable import Freefall

/// Whoever holds a locked phone may be somebody else: a question is announced there, never read out.
struct LockedQuestionTests {
    private let inquiry = Inquiry(
        question: "Göndereyim mi?", place: "Deneme, WhatsApp", content: "Örnek içerik.", yes: "Gönder", no: "Vazgeç"
    )

    @Test("on a locked phone only that there is a question is said, without place, content or name")
    func locked() {
        let said = Assistant.spoken(inquiry, isLocked: true)
        #expect(said == "Sana bir sorum var.")
        #expect(!said.contains("Deneme") && !said.contains("WhatsApp"))
        #expect(!said.contains("Örnek") && !said.contains("Göndereyim"))
    }

    @Test("on an open phone the whole question is said as before")
    func open() {
        #expect(Assistant.spoken(inquiry, isLocked: false) == "Deneme, WhatsApp. Örnek içerik. Göndereyim mi?")
    }
}
