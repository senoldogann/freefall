import Looks
import LooksStudio
import SwiftUI
import Testing

@MainActor
@Suite("No look can lose a function")
struct HomeTests {
    @Test("every part that has something to show is on the screen, and only once", arguments: Look.all, Phase.allCases)
    func parts(look: Look, phase: Phase) throws {
        var expected: Set<HomePart> = [.stage, .notices, .controls, .wordmark, .settings]
        expected.formUnion(phase == .asking ? [.question] : [.words])
        if !phase.isBusy { expected.formUnion([.permission, .past]) }
        let found = try Moments.parts(look, phase, .large)
        #expect(expected.subtracting(found.keys).isEmpty, "missing: \(expected.subtracting(found.keys))")
        #expect(Set(found.keys).subtracting(expected).isEmpty, "nothing to show, but there: \(Set(found.keys).subtracting(expected))")
        for (part, frames) in found { #expect(frames.count == 1, "\(part) is there \(frames.count) times") }
    }

    @Test("the steps of a job are there in every look, below the words or the question", arguments: Look.all, [Phase.working, .asking])
    func steps(look: Look, phase: Phase) throws {
        try Fonts.register()
        for textSize in [DynamicTypeSize.large, .accessibility5] {
            let found = Survey.parts(of: Samples.job(phase), wearing: Taste(look: look.id, family: nil, size: .system), at: textSize)
            let steps = try #require(found[.steps]), above = try #require(found[phase == .asking ? .question : .words]?.first)
            #expect(steps.count == 1 && steps[0].minX >= -0.5 && steps[0].maxX <= 440.5 && steps[0].height > 100, "\(steps)")
            #expect(above.maxY <= steps[0].minY, "\(above) is not above \(steps[0])")
        }
    }

    @Test("nothing sticks out, the stage can be hit with a thumb and does not lie under the bar", arguments: Look.all, [DynamicTypeSize.large, .accessibility5])
    func places(look: Look, textSize: DynamicTypeSize) throws {
        for phase in Phase.allCases {
            let found = try Moments.parts(look, phase, textSize)
            // a list may be pushed sideways
            for (part, frames) in found where part != .past {
                for frame in frames { #expect(frame.minX >= -0.5 && frame.maxX <= 440.5, "\(part) while \(phase) reaches from \(frame.minX) to \(frame.maxX)") }
            }
            let stage = try #require(found[.stage]?.first), bar = try #require(found[.controls]?.first)
            #expect(stage.width >= 88 && stage.height >= 88, "the stage is \(stage.size) while \(phase)")
            #expect(!stage.intersects(bar), "the stage lies under the bar while \(phase)")
        }
    }
}
