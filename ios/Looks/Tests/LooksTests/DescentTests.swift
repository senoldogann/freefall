import Foundation
import Testing

@testable import Looks
@testable import LooksStudio

/// The picture of how a request was done (`Descent`).
@Suite("The picture of a descent")
struct DescentTests {
    static let samples = DescentSamples.all.map(\.descent)

    @Test("no words stand on others, the first beside his word and the last above the ground", arguments: samples)
    func words(descent: Descent) throws {
        let labels = DescentPlan(descent).labels
        #expect(labels.count == descent.moments.count)
        #expect(try #require(labels.first) == DescentPlan.sky)
        #expect(try #require(labels.last) <= DescentPlan.ground - 24)
        for (at, next) in zip(labels.indices, labels.dropFirst()) {
            #expect(next - labels[at] >= (descent.moments[at].more.isEmpty ? 31 : 45) - 0.001, "\(descent.moments[at].what)")
        }
    }

    @Test("the seconds beside the fall can be read, and that of the end is always there", arguments: samples)
    func seconds(descent: Descent) {
        let plan = DescentPlan(descent), heights = plan.timed.sorted().map { plan.point(at: descent.moments[$0].at).y }
        #expect(plan.timed.contains(descent.moments.count - 1) && plan.timed.contains(0))
        #expect(zip(heights, heights.dropFirst()).allSatisfy { $1 - $0 >= DescentPlan.digits })
    }

    @Test("time runs downwards, and the fall stays left of the words", arguments: samples)
    func fall(descent: Descent) {
        let plan = DescentPlan(descent), points = (0...200).map { plan.point(at: descent.total * Double($0) / 200) }
        #expect(zip(points, points.dropFirst()).allSatisfy { $0.y < $1.y })
        #expect(points.allSatisfy { $0.x > 78 && $0.x < 190 })
        #expect(points[0].y == DescentPlan.sky && points[200].y == DescentPlan.ground)
    }

    @Test("a request that was over at once, and one of which nothing is known, are drawn all the same")
    func nothing() {
        let said = Descent.Moment(at: 0, what: "Söyledin", more: "", kind: .said), landed = Descent.Moment(at: 0, what: "Bitti", more: "", kind: .landed)
        #expect(DescentPlan(Descent(said: "saat kaç", moments: [said, landed], thoughts: [], steps: 0)).labels.count == 2)
        #expect(DescentPlan(Descent(said: "", moments: [], thoughts: [], steps: 0)).labels.isEmpty)
    }

    @Test("below the ground stands what it took, in the words of the language", arguments: [
        (Language.turkish, ["26,6 saniye", "17 düşünce", "47 adım", "1 soru"], ["143 saniye", "62 düşünce", "172 adım"]),
        (Language.english, ["26.6 seconds", "17 thoughts", "47 steps", "1 question"], ["143 seconds", "62 thoughts", "172 steps"]),
    ])
    func sums(language: Language, train: [String], exam: [String]) {
        Language.$rehearsed.withValue(language) {
            #expect(Self.samples[0].sums(in: language) == train)
            #expect(Self.samples[1].sums(in: language) == exam)
        }
    }
}
