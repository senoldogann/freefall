import Testing
@testable import Reflex

@Test func aYesThatSaysNothingElseIsToldFromEverythingThatAsksForMore() {
    for said in ["Evet", "evet gönder", "Tamam.", "tamam olur", "Onaylıyorum", "onayliyorum", "gönder", "Lütfen gönder!", "yes", "OK, go ahead"] { #expect(Agreement.isPlain(said, key: "Gönder"), "\(said)") }
    for said in ["", "...", "gönderme", "evet ama yarın gönder", "yalnız Ali'ye gönder", "hayır", "girdim", "okay but later"] { #expect(!Agreement.isPlain(said, key: "Gönder"), "\(said)") }
    #expect(Agreement.isPlain("bir daha yap", key: "Bir daha yap") && !Agreement.isPlain("sil", key: "Gönder"))
}

@Test("a plain no is known from a stop and from a no with more to it")
func refusal() {
    for said in ["Hayır", "hayır.", "Hayır, hayır", "istemiyorum", "No", "No, thanks"] { #expect(Agreement.isRefusal(said), "\(said)") }
    for said in ["", "dur", "vazgeç", "hayır, yarın", "evet", "hayır o değil", "no the other one"] { #expect(!Agreement.isRefusal(said), "\(said)") }
}
