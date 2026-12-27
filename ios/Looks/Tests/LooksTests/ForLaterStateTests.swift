import Testing
@testable import Looks

@Suite("Lists for later")
struct ForLaterStateTests {
    private let one = ForLater(id: "1", title: "Deneme", detail: nil)

    @Test func sourceNotJustCount() {
        #expect(PlanListing.unseen.summary != PlanListing.current([]).summary)
        #expect(PlanListing.saved([]).summary != PlanListing.current([]).summary)
        #expect(PlanListing.saved([one]).rows == [one])
    }

    @Test func onlyTheListAsItIsNowCanBeChanged() {
        #expect(PlanListing.current([one]).canRemove(after: nil) && PlanListing.current([one]).canRemove(after: .uncertain))
        #expect(!PlanListing.current([one]).canRemove(after: .waiting))
        #expect(!PlanListing.saved([one]).canRemove(after: nil) && !PlanListing.unseen.canRemove(after: nil))
    }

    @Test func confirmationKeepsTheTimeAndName() {
        #expect(one.confirmation == "Deneme")
        let named = ForLater(id: "2", title: "Yarın 09.00", detail: "İkinci deneme")
        #expect(named.confirmation == "Yarın 09.00\nİkinci deneme")
    }

    @Test func failedAlarmReadIsNotAnEmptyRead() {
        struct NotAvailable: Error {}
        let failed = AlarmListing<ForLater>(read: { throw NotAvailable() })
        let empty = AlarmListing<ForLater>(read: { [] })
        #expect(failed == .unavailable)
        #expect(empty == .listed([]))
        #expect(failed.summary != empty.summary)
        #expect(failed.map { $0.title } == .unavailable)
    }
}
