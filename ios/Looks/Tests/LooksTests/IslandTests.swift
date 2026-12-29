import Foundation
import LooksStudio
import SwiftUI
import Testing

@testable import Looks

/// Every look in its own letters, plus one representative look each for San Francisco and the widest bundled family.
private let outfits = Look.all.map { Outfit(look: $0.id, family: nil, isDark: true) }
    + [Family.sanFrancisco, .dots].map { Outfit(look: Look.altimeter.id, family: $0, isDark: true) }

@MainActor
@Suite("The Dynamic Island and the lock screen have 160 points")
struct IslandTests {
    /// Measured on pictures of an iPhone 17 Pro Max, 2026-12-25.
    private static let mostBelow: CGFloat = 103
    private static let mostInTheMiddle: CGFloat = 88

    @Test("the expanded island is not higher than the one that is known to fit", arguments: outfits)
    func expanded(outfit: Outfit) throws {
        try Fonts.register()
        for phase in [Phase.working, .asking] {
            var state = Samples.island(phase, outfit)
            state.text = "Uzun bir cümle, çünkü telefonun söyledikleri bazen iki satıra sığmaz ve üçüncüsüne de geçer, sonra da biter."
            let bottom = IslandBottom(state: state) { answers }.onIsland(wearing: outfit), center = IslandCenter(state: state).onIsland(wearing: outfit)
            #expect(Survey.height(of: bottom, width: 372) <= Self.mostBelow, "while \(phase)")
            #expect(Survey.height(of: center, width: 260) <= Self.mostInTheMiddle, "while \(phase)")
        }
    }

    @Test("the card on the lock screen fits, up to the largest text it grows to", arguments: outfits)
    func card(outfit: Outfit) throws {
        try Fonts.register()
        for phase in [Phase.working, .asking] {
            var state = Samples.island(phase, outfit)
            state.text = "Uzun bir cümle, çünkü telefonun söyledikleri bazen iki satıra sığmaz ve üçüncüsüne de geçer, sonra da biter."
            let card = LockCard(state: state) { IslandButtonLabel(.stop) } answers: { answers }.onCard(wearing: outfit).dynamicTypeSize(.accessibility5)
            #expect(Survey.height(of: card, width: 408) <= 160, "while \(phase)")
        }
    }

    @Test("a countdown of an hour and more fits next to the camera when it shrinks", arguments: outfits)
    func countdown(outfit: Outfit) throws {
        try Fonts.register()
        #expect(Survey.width(of: Text(verbatim: "1:59:59").monospacedDigit().typeset(\.body).onIsland(wearing: outfit)) * 0.6 <= 52)
    }

    @Test("the word that asks him to speak is there in full, in every look and family", arguments: outfits)
    func word(outfit: Outfit) throws {
        try Fonts.register()
        // a tenth smaller it is still read at a glance
        #expect(Survey.width(of: ListeningWord.Letters().onIsland(wearing: outfit)) * 0.9 <= ListeningWord.width - 4)
    }

    @Test("work of which nobody hears any more is not shown as going on")
    func notForEver() {
        let now = Date(timeIntervalSince1970: 1_000)
        func until(_ phase: Phase, _ doing: Doing?) -> Date? { IslandState(phase: phase, text: "", altitude: 1, inquiry: nil, outfit: .first, doing: doing).isTrueUntil(from: now) }
        #expect(until(.working, nil) == now + 120 && until(.working, .thinking) == now + 120 && until(.listening, nil) == now + 120)
        // these are true until he does something, or for good
        #expect([until(.working, .waiting), until(.asking, nil), until(.landed, nil), until(.failed, nil), until(.idle, nil)] == [nil, nil, nil, nil, nil])
        let unknown = Samples.island(.asking, .first).unknown
        #expect(unknown.phase == .idle && unknown.inquiry == nil && unknown.text.contains("bilmiyorum"))
    }

    @Test("what it says then has room", arguments: outfits)
    func unknownFits(outfit: Outfit) throws {
        try Fonts.register()
        let state = Samples.island(.working, outfit).unknown
        #expect(Survey.height(of: IslandCenter(state: state).onIsland(wearing: outfit), width: 260) <= Self.mostInTheMiddle)
        #expect(Survey.height(of: LockCard(state: state) { IslandButtonLabel(.stop) } answers: { answers }.onCard(wearing: outfit), width: 408) <= 160)
    }

    private var answers: some View {
        HStack(spacing: 10) {
            IslandAnswerLabel("Vazgeç", isYes: false)
            IslandAnswerLabel("Gönder", isYes: true)
        }
    }
}
