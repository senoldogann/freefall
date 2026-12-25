import LooksStudio
import SwiftUI
import Testing

@testable import Looks

/// Every look in its own letters, in the usual and in the widest ones. All families are equally high; `FontTests` sees to it.
private let outfits = Look.all.flatMap { look in [nil, Family.sanFrancisco, .dots].map { Outfit(look: look.id, family: $0, isDark: true) } }

@MainActor
@Suite("The Dynamic Island and the lock screen have 160 points")
struct IslandTests {
    /// Measured in the app of 2026-12-24, whose question just fits on the phone.
    private static let mostBelow: CGFloat = 111
    private static let mostInTheMiddle: CGFloat = 88

    @Test("the expanded island is not higher than the one that is known to fit", arguments: outfits)
    func expanded(outfit: Outfit) throws {
        try Fonts.register()
        for phase in Phase.allCases {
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
        for phase in Phase.allCases {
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

    private var answers: some View {
        HStack(spacing: 10) {
            IslandAnswerLabel("Vazgeç", isYes: false)
            IslandAnswerLabel("Gönder", isYes: true)
        }
    }
}
