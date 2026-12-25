import SwiftUI

/// A 2027 look on the Dynamic Island and the lock screen: a small picture of the thing itself (`tools/looks/icons.py`), with the sign of the
/// phase on it. While something is being done, an arc goes round it instead.
struct KitBadge: View {
    let flight: Flight
    let isRound: Bool
    @Environment(\.look) private var look
    @Environment(\.lettering) private var lettering
    /// Whatever the look is, a sign on a darkened picture is white.
    private let light = Shade(0xFFFFFF, opacity: 1).color
    private let shade = Shade(0x05070A, opacity: 1).color

    var body: some View {
        Fitted { side in
            let shape = RoundedRectangle(cornerRadius: side * (isRound ? 0.5 : 0.30), style: .continuous)
            // in the smallest of them an arc would be a dot
            let hasArc = flight.phase == .working && side >= 26
            ZStack {
                Image(decorative: "badge.\(look.id.rawValue)", bundle: .module).resizable().scaledToFit()
                if flight.phase != .idle, !hasArc {
                    shape.fill(shade.opacity(0.46))
                    Sign(flight.phase.glyph).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: side * 0.50)).foregroundStyle(light)
                }
            }
            .clipShape(shape)
            .padding(hasArc ? side * 0.15 : 0)
            .overlay {
                if hasArc {
                    let line = StrokeStyle(lineWidth: max(side * 0.075, 2), lineCap: .round)
                    ZStack {
                        Circle().stroke(light.opacity(0.22), style: line)
                        Circle().trim(from: 0, to: 0.28).stroke(.signal, style: line).turning(every: 1.2, isOn: true)
                    }
                    .padding(line.lineWidth / 2)
                }
            }
        }
    }
}
