import Foundation
import Reflex
import Testing

@testable import Freefall

struct PastTests {
    private func turn(_ request: String, result: String, answer: String?) -> Turn {
        Turn(id: UUID(), request: request, result: result, hasWorked: true, date: Date(timeIntervalSince1970: 0), answer: answer)
    }

    private func forgotten(_ words: [String], all: Bool) throws -> Forgotten {
        let bytes = try JSONSerialization.data(withJSONObject: ["words": words, "is_everything": all])
        return try JSONDecoder().decode(Forgotten.self, from: bytes)
    }

    @Test("An unread list loses only the older matching requests and answers")
    func delayedRead() throws {
        let blue = try forgotten(["mavi"], all: false)
        let green = try forgotten(["zümrüt"], all: false)
        let older = turn("deneme mavi", result: "deneme", answer: nil)
        let olderResult = turn("deneme", result: "zümrüt", answer: nil)
        let olderLiveAnswer = turn("deneme", result: "Cevapladım.", answer: "mavi")
        let grey = turn("deneme gri", result: "deneme", answer: nil), anotherGrey = turn("deneme gri", result: "deneme", answer: nil)
        let waiting = Turn.leaving([olderLiveAnswer, older], after: [blue])
        #expect(waiting.isEmpty)
        let unread = [older, grey, olderResult, anotherGrey]
        #expect(Turn.leaving(unread, after: [blue, green]) == [grey, anotherGrey])
    }

    @Test("What a program of the Mac had done keeps its name and is not what he has just said")
    func aProgramIsNotHim() throws {
        var theirs = turn("deneme gönder", result: "deneme", answer: nil)
        theirs.asker = "Claude Code"
        let his = turn("deneme bir", result: "deneme", answer: nil)
        #expect(Turn.lately([theirs, his], at: Date(timeIntervalSince1970: 1)).map(\.words) == ["deneme bir"])
        #expect(try JSONDecoder().decode(Turn.self, from: JSONEncoder().encode(theirs)).asker == "Claude Code")
        // a list from before has no name in it
        #expect(try JSONDecoder().decode(Turn.self, from: JSONEncoder().encode(his)).asker == nil)
    }

    @Test("Forget everything forgets everything; an empty selection forgets nothing")
    func allOrNothing() throws {
        let old = [turn("deneme bir", result: "deneme", answer: nil), turn("deneme iki", result: "deneme", answer: nil)]
        #expect(Turn.leaving(old, after: [try forgotten([], all: true)]).isEmpty)
        #expect(Turn.leaving(old, after: [try forgotten([], all: false)]) == old)
        #expect(Turn.leaving(old, after: []) == old)
    }
}
