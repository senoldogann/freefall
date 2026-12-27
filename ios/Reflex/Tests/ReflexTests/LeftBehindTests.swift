import Testing
@testable import Reflex

@Test func aWordAboutTheRequestThatIsLeftWithTheMacIsNoRequestOfItsOwn() {
    for said in ["Vazgeç", "iptal et.", "Dur!", "boş ver"] { #expect(LeftBehind.meaning(of: said) == .drop, "\(said)") }
    for said in ["Devam et", "kaldığın yerden devam et", "hadi devam et"] { #expect(LeftBehind.meaning(of: said) == .goOn, "\(said)") }
    for said in ["şarkıya devam et", "alarmı iptal et", "saat kaç", ""] { #expect(LeftBehind.meaning(of: said) == .other, "\(said)") }
}
