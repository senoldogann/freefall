import Foundation
import Testing

@testable import Looks

@Suite("ink times")
struct InkTimes {
    func cost(_ name: String, _ times: Int, _ work: () -> Void) {
        let all = (0..<times).map { _ in
            let start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            work()
            return Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start) / 1e6
        }.sorted()
        print("COST", name, String(format: "%.2f ms, best %.2f", all[all.count / 2], all[0]))
    }

    @Test func times() {
        let side = 512
        cost("hills 6", 3) { _ = InkPlane.hills(side: side, count: 6, seed: 1) }
        cost("hills 76", 3) { _ = InkPlane.hills(side: side, count: 76, seed: 1) }
        cost("hills 300 large", 3) { _ = InkPlane.hills(side: 768, count: 300, seed: 1) }
        cost("grain", 3) { _ = InkPlane.grain(side: side) }
        cost("fibres short", 3) { _ = InkPlane.fibres(side: side, count: 3200, length: 8...36, width: 1.1, seed: 14) }
        cost("fibres long", 3) { _ = InkPlane.fibres(side: side, count: 2200, length: 20...72, width: 1.4, seed: 15) }
        cost("channels", 3) { _ = InkPlane.channels(side: side, count: 260, from: 0.56, length: 9...88, width: 2.2, seed: 16) }
        cost("polar", 3) { _ = InkPlane.polar(side: side) }
        cost("splashes", 3) { _ = InkPlane.splashes(side: side, count: 11, from: 0.56, seed: 17) }
        let speed = InkPlane.hills(side: side, count: 76, seed: 1), beyond = Float(256) * (-0.56 + InkPlane.polar(side: side).distance)
        cost("reached", 3) { _ = beyond.reached(at: speed) }
        cost("paper", 2) { _ = InkPaper() }
        cost("ring", 2) { _ = InkRing() }
        let paper = InkPaper(), ring = InkRing()
        for (name, soak) in [("idle", InkSoak(pressure: 0, water: 2, dryness: 0, time: 0)), ("listening", InkSoak(pressure: 14, water: 15, dryness: 0, time: 3)), ("failed", InkSoak(pressure: 6, water: 9, dryness: 0.7, time: 0))] {
            cost("drop \(name)", 20) { let layers = soak.print(on: paper); _ = layers.pigment.picture(in: 0x0C1524); _ = layers.wash.picture(in: 0x2B4A72) }
        }
        for (name, round) in [("working", InkRound(painted: 0.5, wetness: 0)), ("landed", InkRound(painted: 1.1, wetness: 0.3))] {
            cost("ring \(name)", 20) { let layers = round.print(with: ring); _ = layers.pigment.picture(in: 0x0C1524); _ = layers.wash.picture(in: 0x2B4A72) }
        }
    }
}
