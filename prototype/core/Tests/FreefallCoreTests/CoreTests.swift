import CoreGraphics
import Testing

@testable import FreefallCore

private func node(_ role: Role?, _ label: String, y: CGFloat, id: String = "", value: String = "", children: [Node] = []) -> Node {
    Node(
        role: role, isKeyboard: false, isSpinner: false, label: label, identifier: id, value: value, placeholder: "",
        isSelected: label == "Koyu", isEnabled: true,
        frame: CGRect(x: 0, y: y, width: 400, height: 40), children: children
    )
}

private func page(_ children: [Node]) -> Node {
    Node(
        role: nil, isKeyboard: false, isSpinner: false, label: "Ayarlar", identifier: "", value: "", placeholder: "",
        isSelected: false, isEnabled: true,
        frame: CGRect(x: 0, y: 0, width: 440, height: 956), children: children
    )
}

@Test func screenKeepsOnlyUsefulVisibleItems() {
    let screen = encodeScreen(app: "Ayarlar", root: page([
        node(.row, "Genel", y: 100, children: [node(.button, "Genel", y: 100, children: [node(.text, "Genel", y: 100)])]),
        node(.button, "", y: 100, id: "chevron"),
        node(.toggle, "Wi-Fi", y: 200, value: "1"),
        node(.button, "Koyu", y: 300),
        node(.button, "Below the fold", y: 2_000),
    ]))
    #expect(render(screen) == "app \"Ayarlar\"\n1 button \"Genel\"\n2 switch \"Wi-Fi\" = 1\n3 button \"Koyu\", selected")
}

@Test func itemIsFoundAgainAfterThePageMoved() throws {
    let before = encodeScreen(app: "a", root: page([node(.button, "Genel", y: 100)]))
    let after = encodeScreen(app: "a", root: page([node(.button, "Yeni satır", y: 100), node(.button, "Genel", y: 160)]))
    #expect(try #require(relocate(before.items[0], on: after)).center.y == 180)
}

@Test(arguments: [
    ("tap 12", Action.tap(12)),
    ("type 3 \"Ahmet \\\"Can\\\"\"", .type(3, "Ahmet \"Can\"")),
    ("scroll down", .scroll(.down)),
    ("launch \"Saat\"", .launch("Saat")),
    ("answer \"27.2\"", .answer("27.2")),
    ("enter", .enter),
])
func readsActionLines(line: String, expected: Action) throws {
    #expect(try parseAction(line) == expected)
}

@Test(arguments: ["tap", "tap now", "scroll left", "I will tap 3", "type 3 no quotes"])
func refusesAnythingElse(line: String) {
    #expect(throws: UnreadableAction(line: line)) { try parseAction(line) }
}

private func sheet(_ labels: [String]) -> Screen {
    encodeScreen(app: "a", root: page(labels.enumerated().map { node(.button, $1, y: CGFloat(100 + $0 * 60)) }))
}

@Test(arguments: [
    (["Sil"], "Kate Bell'in numarasını bul", Verdict.blocked(.delete)),
    (["Delete Contact"], "Kate Bell kişisini siler misin", .allowed),
    (["Gönder"], "Anneme yoldayım yaz", .allowed),
    (["Gönder"], "Son mesajı oku", .blocked(.send)),
    (["Send"], "E-postalarımı oku", .blocked(.send)),
    (["Send"], "Ali'nin gönderdiği mesajı oku", .blocked(.send)),
    (["Gönder"], "Taslağı aç ama sakın gönderme", .blocked(.send)),
    (["Şimdi Öde", "Vazgeç"], "Ödevimi göster", .blocked(.pay)),
    (["Siparişi Tamamla"], "Sepeti göster", .blocked(.pay)),
    (["Sil"], "Silivri'nin havasına bak", .blocked(.delete)),
    (["sendButton"], "Mesajları göster", .blocked(.send)),
    (["SEND"], "Mesajları göster", .blocked(.send)),
    (["Tamam", "Bu kişiyi silmek üzeresiniz: Sil"], "Kişinin numarasını bul", .blocked(.delete)),
    (["Tamam", "Bağlantı kurulamadı"], "Kişinin numarasını bul", .allowed),
    (["Son Silinenler"], "Fotoğrafları göster", .allowed),
    (["Satın Al"], "Netflix aboneliğimi satın alır mısın", .allowed),
])
func irreversibleControlsNeedTheOwnersWords(labels: [String], task: String, expected: Verdict) {
    let screen = sheet(labels)
    #expect(judge(risk(ofControlNamed: screen.items[0].label, on: screen), task: task, alreadyDone: []) == expected)
}

@Test func irreversibleStepsHappenOncePerTask() {
    #expect(judge(.send, task: "Anneme yoldayım yaz", alreadyDone: [.send]) == .blocked(.send))
}

@Test func typingIntoAButtonIsRefused() {
    #expect(!fits(.type(1, ""), .button))
    #expect(fits(.type(1, "x"), .search))
}

@Test func onlyTimelessHarmlessStepsAreKept() {
    let open = SkillStep.launch(bundleID: "a")
    let tap = SkillStep.tap(Target(role: .button, label: "Genel", ordinal: 0))
    let day = SkillStep.tap(Target(role: .button, label: "25 Cuma", ordinal: 0))
    #expect(isRepeatable(task: "iOS sürümünü söyle", steps: [open, tap], didIrreversibleStep: false))
    #expect(!isRepeatable(task: "Yarına randevu ekle", steps: [open, tap], didIrreversibleStep: false))
    #expect(!isRepeatable(task: "Takvimi aç", steps: [open, day], didIrreversibleStep: false))
    #expect(!isRepeatable(task: "Genel'e gir", steps: [tap], didIrreversibleStep: false))
}

@Test func oneRunIsNotTrustedYet() {
    let skill = Skill(task: "a", steps: [.launch(bundleID: "a")], lastLabels: [], isQuestion: false, confirmations: 1)
    #expect(!learned(skill, known: nil).isTrusted)
    #expect(learned(skill, known: skill).isTrusted)
}

@Test func sameTaskIsRecognisedDespitePunctuation() {
    #expect(skillKey("Karanlık modu  aç!") == skillKey("karanlık modu aç"))
}

@Test func lookOnlySessionsChangeNothing() {
    #expect(Reach.lookOnly.allows(.tap(1), on: .button))
    #expect(!Reach.lookOnly.allows(.tap(1), on: .toggle))
    #expect(!Reach.lookOnly.allows(.type(1, "x"), on: .field))
    #expect(Reach.everything.allows(.tap(1), on: .toggle))
}
