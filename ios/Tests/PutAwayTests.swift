import Foundation
import Looks
import Testing

@testable import Freefall

@Suite("What the owner put away on the first page")
struct PutAwayTests {
    private let start = Date(timeIntervalSince1970: 1_800_000_000)

    @Test("the Mac is missing again a day later, a warning only in other words, and full trust is never hidden")
    func comesBack() throws {
        let soon = Notice.warning("Claude oturumunun son günü: 3 Ocak"), trust = Notice.fullTrust(end: "sen bitirene kadar")
        let put = [.noMac, soon, trust].reduce(PutAway(since: [:])) { $0.with($1, at: start, shown: [.noMac, soon, trust]) }
        // as it comes back from the disk
        let kept = try #require(PutAway(rawValue: put.rawValue))
        #expect(kept == put)
        let (hour, week) = (start + 3600, start + 7 * 24 * 3600)
        #expect(kept.hides(.noMac, at: hour) && !kept.hides(.noMac, at: week) && !kept.hides(.afar, at: hour))
        #expect(kept.hides(soon, at: week) && !kept.hides(.warning("Claude oturumunun son günü: 4 Ocak"), at: hour))
        #expect(!kept.hides(trust, at: hour))
        // what is not said any more is forgotten
        #expect(!kept.with(.afar, at: hour, shown: [.afar]).hides(soon, at: week))
    }
}
