import SwiftUI

/// While the owner speaks every letter is a bar that the voice pushes up.
struct PosterVoice: View {
    let flight: Flight
    let word: PosterWord

    /// How high the letters are when nobody speaks.
    private static let rest = 0.3

    var body: some View {
        PosterLine(word: word, heights: heights).animation(Motion.voice, value: flight.time)
    }

    /// Each letter answers to the voice in its own way, and never twice the same.
    private var heights: PosterHeights {
        let loudness = pow(flight.level, 0.8), time = flight.time
        return PosterHeights(parts: word.letters.indices.map { index in
            let place = Double(index)
            let own = 0.5 + 0.28 * sin(time * (6.1 + 1.7 * sin(place * 2.4)) + place * 1.9) + 0.22 * sin(time * 3.3 - place * 1.1)
            return Self.rest + (1 - Self.rest) * (loudness * (0.3 + 0.7 * own) + 0.04 * own)
        })
    }
}
