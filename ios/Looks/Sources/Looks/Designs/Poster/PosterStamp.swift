import SwiftUI

/// The word of a phase as a square block of short lines, each set so wide that it fills the square.
struct PosterStamp: Shape {
    let phase: Phase

    private var lines: [PosterWord] {
        let lines: [[PosterLetter]] = switch phase {
        case .idle: [[.s, .dottedO, .y], [.l, .e]]
        case .listening: [[.d, .dottedI, .n], [.l, .dottedI, .y, .o], [.r, .u, .m]]
        case .working: [[.y, .a, .p], [.i, .y, .o], [.r, .u, .m]]
        case .asking: [[.o, .n], [.a, .y, .question]]
        case .landed: [[.o, .l], [.d, .u]]
        case .failed: [[.o, .l], [.m, .a], [.d, .i]]
        }
        return lines.map(PosterWord.init(letters:))
    }

    func path(in rect: CGRect) -> Path {
        let lines = lines, gap = rect.height * 0.055
        // a line of few letters is set larger, so it is higher, too
        let units = lines.map { $0.weight(across: rect.width).unit }
        let scale = (rect.height - gap * CGFloat(lines.count - 1)) / units.reduce(0, +)
        var path = Path()
        var y = rect.minY
        for (line, unit) in zip(lines, units) {
            path.addPath(line.outline(in: CGRect(x: rect.minX, y: y, width: rect.width, height: unit * scale)))
            y += unit * scale + gap
        }
        return path
    }
}
