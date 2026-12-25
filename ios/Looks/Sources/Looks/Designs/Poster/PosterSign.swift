import SwiftUI

/// Signs as hard as the letters.
enum PosterSign: Shape {
    case question, check, exclamation

    func path(in rect: CGRect) -> Path {
        switch self {
        case .question:
            let width = rect.width * 0.76
            return PosterWord(letters: [.question]).outline(in: CGRect(x: rect.midX - width / 2, y: rect.minY, width: width, height: rect.height))
        case .check:
            let points: [(CGFloat, CGFloat)] = [(0, 0.56), (0.17, 0.39), (0.37, 0.59), (0.83, 0.13), (1, 0.3), (0.37, 0.93)]
            return Path { path in
                path.addLines(points.map { CGPoint(x: rect.minX + rect.width * $0.0, y: rect.minY + rect.height * $0.1) })
                path.closeSubpath()
            }
        case .exclamation:
            let width = rect.width * 0.34, dot = rect.height * 0.26
            return Path { path in
                path.addRect(CGRect(x: rect.midX - width / 2, y: rect.minY, width: width, height: rect.height * 0.62))
                path.addRect(CGRect(x: rect.midX - width / 2, y: rect.maxY - dot, width: width, height: dot))
            }
        }
    }
}
