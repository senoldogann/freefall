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

    private var answers: some View {
        HStack(spacing: 10) {
            IslandAnswerLabel("Vazgeç", isYes: false)
            IslandAnswerLabel("Gönder", isYes: true)
        }
    }
}
