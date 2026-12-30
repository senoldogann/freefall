import Looks
import LooksStudio
import SwiftUI
import Testing

@MainActor
@Suite("No look can lose a function")
struct HomeTests {
    @Test("every part that has something to show is on the screen, and only once", arguments: Look.all, Phase.allCases)
    func parts(look: Look, phase: Phase) throws {
        var expected: Set<HomePart> = [.stage, .notices, .controls, .wordmark, .history, .settings]
        expected.formUnion(phase == .asking ? [.question] : [.words])
        if !phase.isBusy { expected.formUnion([.permission, .add, .field]) }
        // an answer can be copied and heard again, whether it is a long one or not
        if phase == .landed { expected.insert(.answerKeys) }
        // only for whoever has not asked anything yet; the icon-first looks have their signs instead
        if phase == .idle, !Look.icons.contains(look) { expected.insert(.ideas) }
        let found = try Moments.parts(look, phase, .large)
        #expect(expected.subtracting(found.keys).isEmpty, "missing: \(expected.subtracting(found.keys))")
        #expect(Set(found.keys).subtracting(expected).isEmpty, "nothing to show, but there: \(Set(found.keys).subtracting(expected))")
        for (part, frames) in found { #expect(frames.count == 1, "\(part) is there \(frames.count) times") }
    }

    @Test("the field, choices and removable previews fit", arguments: Look.all, Model.allCases)
    func attachments(look: Look, model: Model) throws {
        try Moments.inEachLanguage {
            try Fonts.register()
            let taste = Taste(look: look.id, family: nil, size: .system)
            for size in [DynamicTypeSize.large, .accessibility5] {
                for items: [AttachmentTray.Item] in [[], Array(repeating: .photo(Data()), count: 4), [.file(String(repeating: "deneme", count: 30) + ".pdf")]] {
                    var state = Samples.used
                    state.tray?.items = items
                    if items.isEmpty { state.tray?.mode = .choosing }
                    let found = Survey.parts(of: state, wearing: taste, at: size, on: model)
                    let bar = try #require(found[.controls]?.first), field = try #require(found[.field]?.first)
                    let keys = found[items.isEmpty ? .choice : .preview] ?? []
                    #expect(keys.count == (items.isEmpty ? 3 : items.count))
                    #expect(field.width >= 120 && bar.maxY <= model.size.height + 0.5)
                    for frame in keys + [field] + (found[.add] ?? []) {
                        #expect(frame.width >= 44 && frame.height >= 44 && frame.minX >= -0.5 && frame.maxX <= model.size.width + 0.5)
                        #expect(bar.insetBy(dx: -0.5, dy: -0.5).contains(frame))
                    }
                    #expect(keys.allSatisfy { !$0.intersects(field) })
                    #expect(!(try #require(found[.stage]?.first)).intersects(bar))
                }
            }
        }
    }

    @Test("a home without a tray has no +, and still its field", arguments: Look.all)
    func noTray(look: Look) throws {
        try Fonts.register()
        let taste = Taste(look: look.id, family: nil, size: .system)
        var state = Samples.used
        #expect(Survey.parts(of: state, wearing: taste, at: .large, on: .large)[.add]?.count == 1)
        state.tray = nil
        let found = Survey.parts(of: state, wearing: taste, at: .large, on: .large)
        #expect(found[.add] == nil && found[.field]?.count == 1)
    }

    @Test("the steps of a job are there in every look, below the words or the question", arguments: Look.all, [Phase.working, .asking])
    func steps(look: Look, phase: Phase) throws {
        try Moments.inEachLanguage {
            try Fonts.register()
            for textSize in [DynamicTypeSize.large, .accessibility5] {
                let found = Survey.parts(of: Samples.job(phase), wearing: Taste(look: look.id, family: nil, size: .system), at: textSize, on: .large)
                let steps = try #require(found[.steps]), above = try #require(found[phase == .asking ? .question : .words]?.first)
                #expect(steps.count == 1 && steps[0].minX >= -0.5 && steps[0].maxX <= 440.5 && steps[0].height > 100, "\(steps)")
                #expect(above.maxY <= steps[0].minY, "\(above) is not above \(steps[0])")
            }
        }
    }

    @Test("nothing sticks out, the stage can be hit with a thumb and does not lie under the bar", arguments: Look.all, [DynamicTypeSize.large, .accessibility5])
    func places(look: Look, textSize: DynamicTypeSize) throws {
        try Moments.inEachLanguage {
            let model = Model.usual
            for phase in [Phase.idle, .working, .asking] {
                let found = try Moments.parts(look, phase, textSize, model)
                // a list may be pushed sideways
                for (part, frames) in found where part != .ideas {
                    for frame in frames { #expect(frame.minX >= -0.5 && frame.maxX <= model.size.width + 0.5, "\(part) while \(phase) on the \(model) phone reaches from \(frame.minX) to \(frame.maxX)") }
                }
                let stage = try #require(found[.stage]?.first), bar = try #require(found[.controls]?.first)
                #expect(stage.width >= 88 && stage.height >= 88, "the stage is \(stage.size) while \(phase) on the \(model) phone")
                #expect(!stage.intersects(bar), "the stage lies under the bar while \(phase) on the \(model) phone")
            }
        }
    }

    @Test("at the first start the button for what iOS has to be asked for is there without scrolling", arguments: Look.all, Model.allCases)
    func permission(look: Look, model: Model) throws {
        try Moments.inEachLanguage {
            try Fonts.register()
            let found = Survey.parts(of: Samples.firstStart, wearing: Taste(look: look.id, family: nil, size: .system), at: .large, on: model)
            let card = try #require(found[.permission]?.first), bar = try #require(found[.controls]?.first)
            // where something goes on below, it fades out above the bar
            let goesOn = (found[.ideas] ?? []).contains { $0.maxY > bar.minY }
            #expect(card.maxY <= bar.minY - (goesOn ? 56 : 0), "the card ends at \(card.maxY), and the bar begins at \(bar.minY)")
        }
    }

    @Test("of a long answer there is the essence, and what unfolds the rest is there without scrolling", arguments: Look.all, Model.allCases)
    func folded(look: Look, model: Model) throws {
        try Moments.inEachLanguage {
            try Fonts.register()
            for (name, state) in Samples.answers {
                let found = Survey.parts(of: state, wearing: Taste(look: look.id, family: nil, size: .system), at: .large, on: model)
                let words = try #require(found[.words]?.first), bar = try #require(found[.controls]?.first), stage = try #require(found[.stage]?.first)
                #expect(words.maxY <= bar.minY, "\(name): the words end at \(words.maxY), and the bar begins at \(bar.minY)")
                #expect(stage.height >= 180, "\(name): the stage is only \(stage.height) high")
                #expect(found[.answerKeys]?.count == 1 && found[.ideas] == nil)
            }
        }
    }

    @Test("an answer that is unfolded has all the width, the small stage beside it and its keys in reach of a thumb", arguments: Look.all, [DynamicTypeSize.large, .accessibility5])
    func unfolded(look: Look, textSize: DynamicTypeSize) throws {
        try Moments.inEachLanguage {
            try Fonts.register()
            let model = Model.usual
            for (name, state) in Samples.answers {
                let found = Survey.parts(ofUnfolded: state, wearing: Taste(look: look.id, family: nil, size: .system), at: textSize, on: model)
                for part in [HomePart.words, .stage, .controls, .answerKeys, .history, .settings] { #expect(found[part]?.count == 1, "\(part) in \(name)") }
                let words = try #require(found[.words]?.first), keys = try #require(found[.answerKeys]?.first), stage = try #require(found[.stage]?.first)
                for frame in [words, keys] { #expect(frame.minX >= -0.5 && frame.maxX <= model.size.width + 0.5, "\(name) reaches from \(frame.minX) to \(frame.maxX)") }
                #expect(stage.height >= 88 && stage.height < 260 && !stage.intersects(keys), "\(name): the stage is at \(stage)")
                #expect(keys.minY > model.size.height * 0.6 && keys.height >= 44)
            }
        }
    }
}
