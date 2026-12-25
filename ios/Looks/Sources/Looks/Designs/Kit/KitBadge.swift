import SwiftUI

/// How a 2027 look draws itself on the Dynamic Island and the lock screen.
enum KitBadgeKind: Hashable {
    case orb, ring, sun, eclipse, capsule, wave, tile, ice, silk
    case filament, mandala, torus, contour, marble, dial
}

/// The look in 20 to 48 points. A ring goes round while something is being done.
struct KitBadge: View {
    let flight: Flight
    var fill: Color
    var kind: KitBadgeKind = .orb
    @Environment(\.lettering) private var lettering
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            ZStack {
                emblem(side)
                if flight.phase == .working, side >= 26 {
                    Circle()
                        .trim(from: 0, to: 0.28)
                        .stroke(colors.signal, style: StrokeStyle(lineWidth: max(side * 0.08, 2), lineCap: .round))
                        .padding(side * 0.06)
                        .turning(every: 1.2, isOn: true)
                } else {
                    Sign(flight.phase.glyph)
                        .font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: side * 0.42))
                        .foregroundStyle(glyphInk)
                }
            }
        }
    }

    private var glyphInk: Color {
        switch kind {
        case .eclipse, .ice, .marble, .capsule: colors.ink
        default: colors.onSignal
        }
    }

    @ViewBuilder
    private func emblem(_ side: CGFloat) -> some View {
        switch kind {
        case .orb:
            Circle().fill(fill)
        case .ring:
            Circle().strokeBorder(fill, lineWidth: max(side * 0.12, 2)).background { Circle().fill(fill.opacity(0.25)) }
        case .sun:
            Circle().fill(fill)
            Circle().strokeBorder(fill.opacity(0.45), lineWidth: max(side * 0.06, 1.5)).padding(-side * 0.04)
        case .eclipse:
            Circle().fill(colors.ground)
            Circle().strokeBorder(fill, lineWidth: max(side * 0.1, 2))
        case .capsule:
            Capsule().fill(fill).padding(.horizontal, side * 0.08)
        case .wave:
            RoundedRectangle(cornerRadius: side * 0.22, style: .continuous).fill(fill)
        case .tile:
            RoundedRectangle(cornerRadius: side * 0.18, style: .continuous).fill(fill)
        case .ice:
            RoundedRectangle(cornerRadius: side * 0.12, style: .continuous).fill(fill.opacity(0.85))
                .overlay { RoundedRectangle(cornerRadius: side * 0.12, style: .continuous).strokeBorder(colors.ink.opacity(0.35), lineWidth: 1) }
        case .silk:
            Ellipse().fill(fill).rotationEffect(.degrees(-28))
        case .filament:
            Capsule().fill(fill).frame(width: side * 0.22, height: side * 0.86)
            Capsule().stroke(fill.opacity(0.7), lineWidth: max(side * 0.06, 1.5)).frame(width: side * 0.62, height: side * 0.28)
        case .mandala:
            Circle().strokeBorder(fill, lineWidth: max(side * 0.08, 1.5))
            Circle().strokeBorder(fill.opacity(0.7), lineWidth: max(side * 0.05, 1)).padding(side * 0.16)
            Circle().fill(fill).padding(side * 0.32)
        case .torus:
            Ellipse().strokeBorder(fill, lineWidth: max(side * 0.1, 2)).rotationEffect(.degrees(-18))
            Ellipse().strokeBorder(fill.opacity(0.55), lineWidth: max(side * 0.06, 1.2)).padding(side * 0.18).rotationEffect(.degrees(-18))
        case .contour:
            RoundedRectangle(cornerRadius: side * 0.28, style: .continuous).strokeBorder(fill, lineWidth: max(side * 0.08, 1.5))
            Capsule().fill(fill).frame(width: side * 0.62, height: max(side * 0.1, 2))
        case .marble:
            Circle().fill(fill.opacity(0.35))
            Circle().strokeBorder(fill, lineWidth: max(side * 0.12, 2))
        case .dial:
            Circle().strokeBorder(fill, lineWidth: max(side * 0.1, 2))
            Circle().fill(fill).frame(width: side * 0.28, height: side * 0.28)
        }
    }
}
