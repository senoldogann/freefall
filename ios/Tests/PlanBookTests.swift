import Foundation
import Testing

@testable import Freefall

/// Invented plans, and nothing here reaches a Mac.
@Suite("Only the Mac changes a plan or takes it away")
struct PlanBookTests {
    private let one = Plan(id: 1, when: "daily 08:00", task: "Birinci deneme", since: "2026-12-29T08:00:04.123456")
    private let two = Plan(id: 2, when: "daily 09:00", task: "İkinci deneme", since: "2026-12-29T09:00:00")

    private func asks(_ kind: PlanChange.Kind) -> PlanChange { PlanChange(plan: one, kind: kind) }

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
        #expect(!book.canChange)
        #expect(book.ask(asks(.remove)) == false)
        #expect(book.rows == [one] && book.change == nil)
    }

    @Test("a plan stays until the list of the Mac is without it")
    func removed() {
        var book = told([one, two])
        #expect(book.ask(asks(.remove)) == true)
        #expect(book.rows == [one, two] && !book.canChange)
        // sent before the Mac heard of it
        book.receive([one, two])
        #expect(book.change == .waiting(asks(.remove)))
        book.receive([two])
        #expect(book.rows == [two] && book.change == nil && book.canChange)
    }

    @Test("without an answer it is not certain, and the next list settles it")
    func uncertain() {
        for list in [[one, two], [two]] {
            var late = told([one, two]), broken = late
            _ = (late.ask(asks(.remove)), broken.ask(asks(.remove)))
            late.timedOut()
            broken.lineChanged()
            #expect(late.change == .uncertain(asks(.remove)) && broken.change == .uncertain(asks(.remove)))
            #expect(late.rows == [one, two] && broken.rows == [one, two])
            late.receive(list)
            broken.receive(list)
            #expect(late.change == nil && broken.change == nil && late.rows == list && broken.rows == list)
        }
    }

    @Test("a plan that changed while he was asked is not taken away")
    func changed() {
        var book = told([one])
        book.receive([Plan(id: one.id, when: two.when, task: two.task)])
        #expect(book.ask(asks(.remove)) == false)
        #expect(book.change == nil)
    }

    @Test("a pause has happened once the plan stands there as another one, and a Mac from before is not asked for it", arguments: [PlanChange.Kind.pause, .goOn, .run])
    func changes(kind: PlanChange.Kind) {
        var book = told([one, two])
        let isAsked = book.ask(asks(kind))
        #expect(isAsked && !book.canChange)
        book.receive([one, two])
        #expect(book.change == .waiting(asks(kind)))
        var other = one
        (other.since, other.isPaused) = ("2026-12-29T10:00:00", kind == .pause)
        book.receive([other, two])
        #expect(book.change == nil && book.canChange && book.rows == [other, two])
        // what he saw before is over
        let isAskedAgain = book.ask(asks(kind))
        #expect(!isAskedAgain)
        let old = Plan(id: 1, when: "daily 08:00", task: "Birinci deneme")
        var before = told([old])
        let (isKnown, isRemoved) = (before.ask(PlanChange(plan: old, kind: kind)), before.ask(PlanChange(plan: old, kind: .remove)))
        #expect(!isKnown && isRemoved)
    }

    @Test("a plan is read as the Mac tells it, and every change names the row that he saw")
    func lines() throws {
        let line = #"""
            {"id":1,"task":"Hava durumunu söyle","since":"2026-12-29T08:00:04.123456","when":"Her gün 08:00","kind":"weekly","days":[1,7],"is_paused":false,"is_running":true,
             "next":"2026-12-30T08:00:00","last":{"at":"2026-12-29T08:00:00","text":"Güneşli.","has_worked":true}}
            """#
        let plan = try JSONDecoder().decode(Plan.self, from: Data(line.utf8))
        #expect(plan.kind == .weekly && plan.days == [1, 7] && plan.isPaused == false && plan.isRunning == true && plan.next == "2026-12-30T08:00:00")
        #expect(plan.last == Plan.Last(at: "2026-12-29T08:00:00", text: "Güneşli.", hasWorked: true))
        #expect(try JSONDecoder().decode(Plan.self, from: JSONEncoder().encode(plan)) == plan)
        let place = try JSONDecoder().decode(Plan.self, from: Data(#"{"id":1001,"task":"Listeyi hatırlat","since":"2026-12-29T09:00:00","when":"Eve her varışta","kind":"place","is_every":true,"is_paused":false,"is_running":false,"watch":{"place":"home","edge":"arrive"}}"#.utf8))
        #expect(place.kind == .place && place.isEvery == true && place.next == nil && place.last == nil && place.watch?.place == "home")

        func written(_ value: some Encodable) throws -> [String: String] {
            let fields = try #require(try JSONSerialization.jsonObject(with: JSONEncoder().encode(value)) as? [String: Any])
            return fields.mapValues { "\($0)" }
        }
        let row = ["id": "1", "task": plan.task, "since": "2026-12-29T08:00:04.123456"]
        for (kind, more) in [(PlanChange.Kind.remove, ["type": "unplan"]), (.run, ["type": "run_plan"]), (.pause, ["type": "pause_plan", "is_paused": "1"]), (.goOn, ["type": "pause_plan", "is_paused": "0"])] {
            #expect(try written(ToMac.plan(PlanChange(plan: plan, kind: kind))) == row.merging(more) { $1 })
        }
        #expect(try written(PlanChange(plan: plan, kind: .pause, localTime: "2026-12-29T10:00:00"))["local_time"] == "2026-12-29T10:00:00")
        #expect(try written(KeptPlans.Start.now(plan)) == row)
        #expect(try written(KeptPlans.Start.due(.init(plan: 1, at: "2026-12-30T08:00:00"), task: plan.task)) == ["plan": "1", "at": "2026-12-30T08:00:00", "task": plan.task])
    }

    @Test("a file from before says only with plans in it that a list was told")
    func fileFromBefore() throws {
        func read(_ plans: String) throws -> LastSeen {
            try JSONDecoder().decode(LastSeen.self, from: Data("{\"plans\":\(plans),\"memory\":[],\"brains\":[]}".utf8))
        }
        #expect(try read("[]").savedPlans == nil)
        #expect(try read(#"[{"id":1,"when":"daily 08:00","task":"Birinci deneme"}]"#).savedPlans == [Plan(id: 1, when: "daily 08:00", task: "Birinci deneme")])
        var seen = try read("[]")
        seen.record(plans: [])
        #expect(try JSONDecoder().decode(LastSeen.self, from: JSONEncoder().encode(seen)).savedPlans == [])
    }
}
