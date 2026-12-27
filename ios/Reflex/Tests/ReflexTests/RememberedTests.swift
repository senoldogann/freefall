import Foundation
import Testing

@testable import Reflex

/// The same line as in the Mac's tests.
@Test func readsWhatTheMacRemembers() throws {
    let line = #"[{"id":"fact:12","kind":"wish","text":"Kahveyi sütlü içiyorsun.","reason":"Öyle dedin.","is_locked":false},{"id":"use:com.apple.Maps","kind":"usage","text":"Harita","reason":"Son 7 günde 1 gün, 1 kez.","is_locked":null}]"#
    let rows = try JSONDecoder().decode([Remembered].self, from: Data(line.utf8))
    #expect(rows.map(\.kind) == [.wish, .usage])
    #expect(rows.map(\.isLocked) == [false, nil])
    #expect(rows[0] == Remembered(id: "fact:12", kind: .wish, text: "Kahveyi sütlü içiyorsun.", reason: "Öyle dedin.", isLocked: false))
}

/// What the Mac reads, key by key.
@Test(arguments: [
    (Correction.forget(id: "fact:12"), #"{"do":"forget","id":"fact:12"}"#),
    (.change(id: "fact:12", text: "Kahveyi sütsüz içiyorsun."), #"{"do":"change","id":"fact:12","text":"Kahveyi sütsüz içiyorsun."}"#),
    (.lock(id: "fact:12", isLocked: true), #"{"do":"lock","id":"fact:12","is_locked":true}"#),
    (.forgetEverything, #"{"do":"forget_everything"}"#),
])
func writesWhatTheOwnerWants(correction: Correction, line: String) throws {
    let encoder = JSONEncoder()
    encoder.outputFormatting = .sortedKeys
    #expect(String(decoding: try encoder.encode(correction), as: UTF8.self) == line)
}

@Test func whatIsForgottenIsFoundInPastRequests() throws {
    let forgotten = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":["annem","Fatma Hanım","Ali","ortak","oğul"],"is_everything":false}"#.utf8))
    for text in ["Anneme geliyorum yaz", "annemden gelen mesajı oku", "Fatma Hanım'a yazdım.", "Son mesaj Fatma Hanımdan", "Ali'yi ara", "aliye yaz", "Ortağıma yaz", "Oğlumu ara"] {
        #expect(forgotten.concerns(text), "\(text)")
    }
    for text in ["Alışveriş listesini aç", "Fatma'yı ara", "Hanımeli çiçeği ara", "Müzik aç", ""] {
        #expect(!forgotten.concerns(text), "\(text)")
    }
    let everything = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":[],"is_everything":true}"#.utf8))
    #expect(everything.concerns("Müzik aç"))
}

@Test func forgottenNamesLeaveWhatThePhoneKeeps() throws {
    let known = ["ali": "1", "fatmahanim": "2", "fatma": "3", "annem": "4", "mehmet": "5"]
    let forgotten = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":["Ali","Fatma Hanım","annem"],"is_everything":false}"#.utf8))
    #expect(forgotten.leaving(known) == ["mehmet": "5"])
    let foreign = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":["Päivi","Fatma Yılmaz","O'Neil"],"is_everything":false}"#.utf8))
    #expect(foreign.leaving(["paivi": "1", "yilmaz": "2", "osman": "3", "oneil": "4"]) == ["osman": "3"])
    let everything = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":[],"is_everything":true}"#.utf8))
    #expect(everything.leaving(known).isEmpty)
}

@Test func misheardNamesLeaveWithWhomTheyMean() throws {
    let known = ["fetma": "1", "mehmet": "2"]
    let forgotten = try JSONDecoder().decode(Forgotten.self, from: Data(#"{"words":["Fatma"],"is_everything":false}"#.utf8))
    #expect(forgotten.leaving(known) == known)
    #expect(forgotten.leaving(known, called: ["1": "Fatma Yılmaz", "2": "Mehmet Kaya"]) == ["mehmet": "2"])
    #expect(forgotten.leaving(known, called: nil).isEmpty)
    #expect(forgotten.leaving(known, called: ["2": "Mehmet Kaya"]) == ["mehmet": "2"])
}
