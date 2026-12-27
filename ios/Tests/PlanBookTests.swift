import Foundation
import Testing

@testable import Freefall

/// Invented plans, and nothing here reaches a Mac.
@Suite("Only the Mac takes a plan away")
struct PlanBookTests {
    private let one = Plan(id: 1, when: "daily 08:00", task: "Birinci deneme")
    private let two = Plan(id: 2, when: "daily 09:00", task: "İkinci deneme")

    /// With a Mac that has told these.
    private func told(_ plans: [Plan]) -> PlanBook {
        var book = PlanBook(saved: nil)
        book.lineChanged()
        book.receive(plans)
        return book
    }

    @Test("a list that never came is not an empty one")
    func neverTold() {
        var book = PlanBook(saved: nil)
        #expect(!book.hasSeenList && !book.isCurrent)
        book.lineChanged()
        #expect(!book.hasSeenList && !book.isCurrent)
        book.receive([])
        #expect(book.hasSeenList && book.isCurrent)
        book.lineChanged()
        #expect(book.hasSeenList && !book.isCurrent)
    }

    @Test("without the Mac nothing is taken away")
    func away() {
        var book = PlanBook(saved: [one])
        #expect(!book.canRemove)
        #expect(book.remove(one) == false)
        #expect(book.rows == [one] && book.removal == nil)
    }

    @Test("a plan stays until the list of the Mac is without it")
    func removed() {
        var book = told([one, two])
        #expect(book.remove(one) == true)
        #expect(book.rows == [one, two] && !book.canRemove)
        // sent before the Mac heard of it
        book.receive([one, two])
        #expect(book.removal == .waiting(one))
        book.receive([two])
        #expect(book.rows == [two] && book.removal == nil && book.canRemove)
    }

    @Test("without an answer it is not certain, and the next list settles it")
    func uncertain() {
        for list in [[one, two], [two]] {
            var late = told([one, two]), broken = late
            _ = (late.remove(one), broken.remove(one))
            late.timedOut()
            broken.lineChanged()
            #expect(late.removal == .uncertain(one) && broken.removal == .uncertain(one))
            #expect(late.rows == [one, two] && broken.rows == [one, two])
            late.receive(list)
            broken.receive(list)
            #expect(late.removal == nil && broken.removal == nil && late.rows == list && broken.rows == list)
        }
    }

    @Test("a plan that changed while he was asked is not taken away")
    func changed() {
        var book = told([one])
        book.receive([Plan(id: one.id, when: two.when, task: two.task)])
        #expect(book.remove(one) == false)
        #expect(book.removal == nil)
    }

    @Test("a file from before says only with plans in it that a list was told")
    func fileFromBefore() throws {
        func read(_ plans: String) throws -> LastSeen {
            try JSONDecoder().decode(LastSeen.self, from: Data("{\"plans\":\(plans),\"memory\":[],\"brains\":[]}".utf8))
        }
        #expect(try read("[]").savedPlans == nil)
        #expect(try read(#"[{"id":1,"when":"daily 08:00","task":"Birinci deneme"}]"#).savedPlans == [one])
        var seen = try read("[]")
        seen.record(plans: [])
        #expect(try JSONDecoder().decode(LastSeen.self, from: JSONEncoder().encode(seen)).savedPlans == [])
    }
}
