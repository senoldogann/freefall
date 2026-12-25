import SwiftUI

/// One gigantic word, which is the button. A new one falls from above and presses the old one flat against the ground.
struct PosterStage: View {
    let flight: Flight
    /// The word on the stage, and after it the one that it pushes away.
    @State private var words: [Word]
    @Environment(\.look) private var look

    private struct Word: Identifiable {
        let id: Int
        let phase: Phase
    }

    init(flight: Flight) {
        self.flight = flight
        _words = State(initialValue: [Word(id: 0, phase: flight.phase)])
    }

    var body: some View {
        let newest = words[0].id
        GeometryReader { area in
            Moving(value: area.size.height) { ground in
                Moving(value: Double(newest)) { count in
                    // 0 when the new word appears, 1 when it hits the ground, and then for a moment a little more
                    stage(fallen: max(count - Double(newest) + 1, 0)).frame(height: ground)
                }
                .animation(flight.isStill ? nil : look.motion.settle, value: newest)
            }
            .animation(flight.isStill ? nil : look.motion.flow, value: area.size.height)
        }
        .scaleEffect(y: flight.isPressed ? 0.95 : 1, anchor: .bottom)
        .animation(flight.isStill ? nil : look.motion.quick, value: flight.isPressed)
        .padding(.horizontal, PosterHome.margin)
        .contentShape(.rect)
        .onChange(of: flight.phase) { _, phase in words = [Word(id: newest + 1, phase: phase), words[0]] }
    }

    private func stage(fallen: Double) -> some View {
        let hasLanded = fallen > 0.99
        return ZStack {
            ForEach(hasLanded ? [words[0]] : words) { word in
                let isNew = word.id == words[0].id
                PosterScene(flight: flight.with { $0.phase = word.phase })
                    .printed(word.phase == .asking ? .alarm : .sheet)
                    // what would go beyond the ground presses the new word together
                    .scaleEffect(y: isNew ? 1 - abs(1 - fallen) : 1 - fallen, anchor: isNew && !hasLanded ? .top : .bottom)
                    .transition(.identity)
            }
        }
    }
}

/// Hands on a number that is on its way to another one.
private struct Moving<Content: View>: View, Animatable {
    var value: Double
    @ViewBuilder let content: (Double) -> Content

    nonisolated var animatableData: Double {
        get { value }
        set { value = newValue }
    }

    var body: some View { content(value) }
}

/// What the poster shows in a phase.
private struct PosterScene: View {
    let flight: Flight

    var body: some View {
        let word = PosterWord.of(flight.phase)
        switch flight.phase {
        case .idle, .asking, .landed: PosterLine(word: word, heights: PosterHeights(parts: []))
        case .listening: PosterVoice(flight: flight, word: word)
        case .working: PosterWork(flight: flight, word: word)
        case .failed: PosterTorn(word: word)
        }
    }
}
