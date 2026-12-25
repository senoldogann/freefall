import SwiftUI

/// How a 2027 look draws itself on the Dynamic Island and the lock screen.
enum KitBadgeKind: Hashable {
    /// Filled, with the sign on the colour.
    case orb, sun, capsule, wave, tile, ice, silk, dial
    /// Only lines, with the sign on whatever is behind.
    case ring, eclipse, filament, mandala, torus, contour, marble

    fileprivate var isFilled: Bool {
        switch self {
        case .orb, .sun, .capsule, .wave, .tile, .ice, .silk, .dial: true
        case .ring, .eclipse, .filament, .mandala, .torus, .contour, .marble: false
        }
    }
}

/// The look in 20 to 48 points. While something is being done, an arc goes round where the sign is otherwise.
struct KitBadge: View {
    let flight: Flight
    let fill: Shade
    let kind: KitBadgeKind
    @Environment(\.lettering) private var lettering
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            let ink = kind.isFilled ? fill.counterpart.color : colors.ink
            ZStack {
                emblem(side)
                // in the smallest of them an arc would be a dot
                if flight.phase == .working, side >= 26 {
                    let line = StrokeStyle(lineWidth: max(side * 0.08, 2), lineCap: .round)
                    ZStack {
                        Circle().stroke(ink.opacity(0.25), style: line)
                        Circle().trim(from: 0, to: 0.28).stroke(ink, style: line).turning(every: 1.2, isOn: true)
                    }
                    .frame(width: side * 0.42, height: side * 0.42)
                } else {
                    Sign(flight.phase.glyph)
                        .font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: side * 0.42))
                        .foregroundStyle(ink)
                }
            }
        }
    }

    @ViewBuilder
    private func emblem(_ side: CGFloat) -> some View {
        let color = fill.color
        switch kind {
        case .orb, .silk:
            Circle().fill(color)
        case .sun:
            Circle().fill(color)
            Circle().strokeBorder(color.opacity(0.45), lineWidth: max(side * 0.06, 1.5)).padding(-side * 0.04)
        case .capsule:
            Capsule().fill(color).padding(.horizontal, side * 0.08)
        case .wave:
            RoundedRectangle(cornerRadius: side * 0.22, style: .continuous).fill(color)
        case .tile:
            RoundedRectangle(cornerRadius: side * 0.18, style: .continuous).fill(color)
        case .ice:
            RoundedRectangle(cornerRadius: side * 0.12, style: .continuous).fill(color)
                .overlay { RoundedRectangle(cornerRadius: side * 0.12, style: .continuous).strokeBorder(colors.ink.opacity(0.35), lineWidth: 1) }
        case .dial:
            Circle().strokeBorder(color, lineWidth: max(side * 0.06, 1.5))
            Circle().fill(color).padding(side * 0.13)
        case .ring:
            Circle().strokeBorder(color, lineWidth: max(side * 0.12, 2)).background { Circle().fill(color.opacity(0.25)) }
        case .eclipse:
            Circle().fill(.ground)
            Circle().strokeBorder(color, lineWidth: max(side * 0.1, 2))
        case .marble:
            Circle().fill(color.opacity(0.35))
            Circle().strokeBorder(color, lineWidth: max(side * 0.12, 2))
        case .torus:
            Ellipse().strokeBorder(color, lineWidth: max(side * 0.09, 2)).frame(height: side * 0.8).rotationEffect(.degrees(-18))
        case .contour:
            RoundedRectangle(cornerRadius: side * 0.28, style: .continuous).strokeBorder(color, lineWidth: max(side * 0.08, 1.5))
        case .mandala:
            Circle().strokeBorder(color, lineWidth: max(side * 0.08, 1.5))
            Circle().strokeBorder(color.opacity(0.45), lineWidth: max(side * 0.04, 1)).padding(side * 0.13)
        case .filament:
            Capsule().strokeBorder(color, lineWidth: max(side * 0.08, 1.5)).frame(width: side * 0.76)
        }
    }
}
