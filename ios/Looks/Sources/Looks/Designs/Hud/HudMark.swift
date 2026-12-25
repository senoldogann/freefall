import SwiftUI

/// What is going on, on the other side of the camera: strokes with square ends, like everything else on the pane. While
/// something is being done it is the altitude, the same scale as at the edge of the first page.
struct HudMark: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering

    var body: some View {
        Fitted { side in
            let unit = side / 24
            Group {
                switch flight.phase {
                case .idle:
                    Sign(.microphone).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: 17 * unit))
                case .listening:
                    HStack(spacing: 2 * unit) {
                        ForEach([8, 15, 22, 11, 17], id: \.self) { height in Rectangle().frame(width: 2.6 * unit, height: height * unit) }
                    }
                case .working:
                    ZStack {
                        HudGauge(altitude: 1).opacity(0.36)
                        HudGauge(altitude: flight.altitude)
                    }
                case .asking:
                    // the question itself stands on the other side
                    Sign(.hand).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: 18 * unit))
                case .landed:
                    Path { $0.addLines([CGPoint(x: 2.6 * unit, y: 12.6 * unit), CGPoint(x: 9.2 * unit, y: 19.2 * unit), CGPoint(x: 21.6 * unit, y: 5.4 * unit)]) }
                        .stroke(.signal, lineWidth: 3.2 * unit)
                case .failed:
                    VStack(spacing: 2.4 * unit) {
                        Rectangle().frame(width: 3.4 * unit, height: 13.4 * unit)
                        Rectangle().frame(width: 3.4 * unit, height: 3.4 * unit)
                    }
                }
            }
            .foregroundStyle(.signal)
        }
    }
}

/// A beam that sinks along five ticks, drawn on a grid of 24 fields.
@Animatable
private struct HudGauge: Shape {
    var altitude: Double

    func path(in rect: CGRect) -> Path {
        let unit = min(rect.width, rect.height) / 24
        return Path { path in
            for step in 0...4 where Double(step) / 4 <= altitude {
                let length: CGFloat = step.isMultiple(of: 2) ? 10 : 6
                path.addRect(CGRect(x: (17 - length) * unit, y: (20.9 - CGFloat(step) * 4.95) * unit, width: length * unit, height: 2.2 * unit))
            }
            path.addRect(CGRect(x: 18.6 * unit, y: (23.1 - 22 * altitude) * unit, width: 4 * unit, height: 22 * altitude * unit))
        }
    }
}
