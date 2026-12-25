import SwiftUI

/// One drop. A smaller one goes round it while something is being done, and a question makes it warm.
struct DropBadge: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering

    var body: some View {
        let colours = DropColours(scheme: .dark)
        let isAsking = flight.phase == .asking, isWarm = isAsking || flight.phase == .failed, isWorking = flight.phase == .working
        Fitted { side in
            ZStack {
                Circle()
                    .fill(water(colours, isWarm: isWarm).shadow(.inner(color: colours.edge.opacity(0.7), radius: side * 0.09, x: -side * 0.03, y: -side * 0.06)).shadow(.inner(color: colours.rim, radius: side * 0.03, x: side * 0.025, y: side * 0.035)))
                    .overlay(alignment: .topLeading) {
                        Ellipse().fill(.white.opacity(0.9)).frame(width: side * 0.24, height: side * 0.13).rotationEffect(.degrees(-38)).offset(x: side * 0.13, y: side * 0.16)
                    }
                    .frame(width: side * (isWorking ? 0.64 : 0.94), height: side * (isWorking ? 0.64 : 0.94))
                if isWorking {
                    Circle().fill(.signal).frame(width: side * 0.2, height: side * 0.2).offset(y: -side * 0.4).frame(width: side, height: side).turning(every: 1.3, isOn: true)
                } else if isAsking || side >= 34 {
                    Sign(flight.phase.glyph)
                        .font(lettering.font(Cut(.rounded, .footnote, .heavy), points: side * (isAsking ? 0.56 : 0.42)))
                        .foregroundStyle(isAsking ? Shade(0x2A0B04, opacity: 1).color : .white)
                }
            }
        }
    }

    private func water(_ colours: DropColours, isWarm: Bool) -> LinearGradient {
        let warm = [0xFFA088, 0xFF7A5C].map { Shade($0, opacity: 1).color }, cool = [0x0F7A71, 0x35CDBC].map { Shade($0, opacity: 1).color }
        return LinearGradient(colors: isWarm ? warm : cool, startPoint: .top, endPoint: .bottom)
    }
}
