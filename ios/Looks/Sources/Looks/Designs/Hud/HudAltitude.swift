import SwiftUI

/// The way down, as a scale along the right edge of the phone. The ground is at the bottom, and a window with the altitude sinks
/// towards it.
struct HudAltitude: View {
    let flight: Flight
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.lettering) private var lettering

    /// Where a jump begins, in metres.
    static let top = 4000.0
    /// Room for half a window above the first and below the last tick.
    static let margin: CGFloat = 16

    var body: some View {
        ZStack {
            HudScale(colors: colors, lettering: lettering)
            // nobody knows how high it is when something has failed
            if flight.phase != .failed {
                HudWindow(metres: (flight.altitude * Self.top / 10).rounded() * 10, colors: colors, lettering: lettering)
                    .animation(look.motion.settle, value: flight.altitude)
            }
        }
        .lineHeight(nil)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    static func height(of metres: Double, in size: CGSize) -> CGFloat { size.height - margin - (size.height - 2 * margin) * metres / top }
}

private struct HudScale: View {
    let colors: Colors
    let lettering: Lettering

    private static let thousands = Cut(.cockpit, .footnote, .semibold)
    private static let hundreds = Cut(.cockpit, .footnote, .regular)

    var body: some View {
        Canvas { context, size in
            // on its side the phone has room for every second tick
            for step in stride(from: 0, through: 80, by: size.height < 400 ? 2 : 1) {
                let y = HudAltitude.height(of: Double(step) * 50, in: size), isMain = step.isMultiple(of: 20), isHalf = step.isMultiple(of: 10)
                let tick = Path { $0.addLines([CGPoint(x: size.width, y: y), CGPoint(x: size.width - (isMain ? 18 : isHalf ? 12 : 6), y: y)]) }
                context.stroke(tick, with: .color(colors.signal.opacity(isMain ? 0.9 : isHalf ? 0.6 : 0.36)), lineWidth: isMain ? 1.5 : 1)
                guard isMain, step > 0 else { continue }
                let number = Text("\(Text(verbatim: "\(step / 20)").font(lettering.font(Self.thousands, points: 15)))\(Text(verbatim: "000").font(lettering.font(Self.hundreds, points: 10.5)))")
                context.draw(number.foregroundStyle(colors.soft), at: CGPoint(x: size.width - 23, y: y), anchor: .trailing)
            }
            // the ground, hatched as in a drawing
            let ground = HudAltitude.height(of: 0, in: size)
            context.stroke(Path { path in
                for step in 0..<4 { path.addLines([CGPoint(x: size.width - CGFloat(step) * 6, y: ground), CGPoint(x: size.width - CGFloat(step) * 6 - 7, y: ground + 9)]) }
            }, with: .color(colors.signal.opacity(0.5)), lineWidth: 1)
        }
    }
}

/// The number runs in it like the drum of an old altimeter, and a beam at the edge shows how far it still is.
@Animatable
private struct HudWindow: View {
    var metres: Double
    @AnimatableIgnored let colors: Colors
    @AnimatableIgnored let lettering: Lettering

    init(metres: Double, colors: Colors, lettering: Lettering) {
        self.metres = metres
        self.colors = colors
        self.lettering = lettering
    }

    private static let digits = Cut(.cockpit, .headline, .semibold)

    var body: some View {
        Canvas { context, size in
            let y = HudAltitude.height(of: metres, in: size), ground = HudAltitude.height(of: 0, in: size)
            context.fill(Path(CGRect(x: size.width - 3, y: y, width: 3, height: ground - y)), with: .color(colors.signal))
            let box = CGRect(x: size.width - 70, y: y - 14, width: 52, height: 28)
            let frame = Path { path in
                path.addLines([
                    CGPoint(x: box.minX + 6, y: box.minY), CGPoint(x: box.maxX, y: box.minY), CGPoint(x: box.maxX + 11, y: y), CGPoint(x: box.maxX, y: box.maxY),
                    CGPoint(x: box.minX + 6, y: box.maxY), CGPoint(x: box.minX, y: box.maxY - 6), CGPoint(x: box.minX, y: box.minY + 6),
                ])
                path.closeSubpath()
            }
            context.fill(frame, with: .color(colors.ground))
            context.stroke(frame, with: .color(colors.signal), lineWidth: 1.5)
            context.clip(to: Path(box.insetBy(dx: 0, dy: 2)))
            for drum in HudDrum.all(showing: metres) {
                // both sizes stand on one line
                let size = drum.isLarge ? 19.0 : 15, rise = drum.isLarge ? -1.4 : 0, line = 21.0
                for (digit, shift) in [(drum.digit, drum.turned), ((drum.digit + 1) % 10, drum.turned - 1)] where !(drum.isBlank && digit == 0) {
                    let text = Text(verbatim: "\(digit)").font(lettering.font(Self.digits, points: size)).foregroundStyle(colors.ink)
                    context.draw(text, at: CGPoint(x: box.maxX - 3 - drum.place, y: y + rise + shift * line), anchor: .center)
                }
            }
        }
    }
}

/// One digit of a counter, and how far it has turned to the next one.
struct HudDrum: Equatable {
    let digit: Int
    /// 0 shows the digit, 1 the next one.
    let turned: Double
    /// From the right edge of the window to the middle of the digit.
    let place: Double
    /// The thousands are larger, as in a real one.
    let isLarge: Bool
    /// A zero that no digit stands in front of is left out.
    let isBlank: Bool

    /// As in every mechanical counter a digit turns only while the one behind it goes from 9 to 0.
    static func all(showing metres: Double) -> [HudDrum] {
        let value = max(metres, 0) / 10, tens = value.rounded(.down), rest = value - tens
        let (ten, hundred, thousand) = (Int(tens) % 10, Int(tens) / 10 % 10, Int(tens) / 100)
        let turnsHundred = ten == 9 ? rest : 0, turnsThousand = hundred == 9 ? turnsHundred : 0
        return [
            HudDrum(digit: 0, turned: 0, place: 4.5, isLarge: false, isBlank: false),
            HudDrum(digit: ten, turned: rest, place: 14, isLarge: false, isBlank: tens < 10),
            HudDrum(digit: hundred, turned: turnsHundred, place: 23.5, isLarge: false, isBlank: tens < 100),
            HudDrum(digit: thousand, turned: turnsThousand, place: 34.6, isLarge: true, isBlank: true),
        ]
    }
}
