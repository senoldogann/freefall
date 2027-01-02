import Testing
@testable import Reflex

@Test func aYesThatSaysNothingElseIsToldFromEverythingThatAsksForMore() {
    for said in ["Evet", "evet gönder", "Tamam.", "tamam olur", "Onaylıyorum", "onayliyorum", "gönder", "Lütfen gönder!", "yes", "OK, go ahead"] { #expect(Agreement.isPlain(said, key: "Gönder"), "\(said)") }
    for said in ["", "...", "gönderme", "evet ama yarın gönder", "yalnız Ali'ye gönder", "hayır", "girdim", "okay but later"] { #expect(!Agreement.isPlain(said, key: "Gönder"), "\(said)") }
    #expect(Agreement.isPlain("bir daha yap", key: "Bir daha yap") && !Agreement.isPlain("sil", key: "Gönder"))
}
