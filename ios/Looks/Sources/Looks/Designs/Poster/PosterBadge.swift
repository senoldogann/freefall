import SwiftUI

/// A solid tile with a sign cut out of it. A question turns it red.
struct PosterBadge: View {
    let flight: Flight

    /// In the small islands the corners of a larger tile would touch the round edge.
    private static let small: CGFloat = 22

    var body: some View {
        Fitted { place in
            let side = place > 30 ? place : min(place, Self.small)
            sign(side).frame(width: side, height: side)
        }
    }

    @ViewBuilder
    private func sign(_ side: CGFloat) -> some View {
        switch flight.phase {
        case .idle: PosterDrop().fill(.signal)
        case .listening: PosterTile { PosterBars(text: flight.status) }
        // the block comes down with the work, until the tile is full
        case .working: PosterFall(block: 0.84 - 0.5 * flight.altitude, side: side)
        case .asking: PosterTile { PosterSign.question }.printed(.alarmTile)
        case .landed: PosterTile { PosterSign.check }
        case .failed: PosterTile { PosterSign.exclamation }
        }
    }
}

private struct PosterTile<Sign: Shape>: View {
    @ViewBuilder let sign: () -> Sign

    var body: some View {
        Fitted { side in
            Rectangle().fill(.signal).overlay { sign().fill(.onSignal).padding(side * 0.17) }
        }
    }
}

/// The voice as bars. They change with every word that was understood, because nothing here can follow the voice itself.
private struct PosterBars: Shape {
    let text: String

    func path(in rect: CGRect) -> Path {
        let count = 4, width = rect.width * 0.17, step = (rect.width - width) / CGFloat(count - 1)
        return Path { path in
            for bar in 0..<count {
                let height = rect.height * (0.66 + 0.34 * sin(Double(text.count) * 1.9 + Double(bar) * 2.1))
                path.addRect(CGRect(x: rect.minX + CGFloat(bar) * step, y: rect.midY - height / 2, width: width, height: height))
            }
        }
    }
}
