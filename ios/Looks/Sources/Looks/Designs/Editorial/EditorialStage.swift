import SwiftUI

/// A page of a magazine whose only picture is a sign of punctuation: a quotation mark until somebody speaks, three dots while something
/// is being done, a question mark, a full stop. The voice is the line of a pen.
struct EditorialStage: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            ZStack {
                Text(verbatim: mark)
                    .font(lettering.font(Cut(.paper, .largeTitle, .heavy), points: area.size.height * size))
                    .foregroundStyle(.ink)
                    .fixedSize()
                    .offset(y: area.size.height * drop)
                    .contentTransition(.interpolate)
                    .opacity(flight.phase == .listening ? 0 : 1)
                Rectangle()
                    .fill(ShaderLibrary.bundle(.module).penLine(.boundingRect, .float(flight.time), .float(flight.phase == .listening ? max(flight.level, 0.05) : 0), .color(colors.ink)))
                    .frame(width: area.size.width + 40, height: area.size.height * 0.62)
                    .offset(y: flight.phase == .listening ? 0 : area.size.height * 0.42)
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
        .accessibilityHidden(true)
    }

    private var mark: String {
        switch flight.phase {
        case .idle, .listening: "\u{201C}"
        case .working: "\u{2026}"
        case .asking: "?"
        case .landed: "."
        case .failed: "!"
        }
    }

    /// Quotation marks and dots use only a part of the height that the letters of a font have.
    private var size: Double {
        switch flight.phase {
        case .idle, .listening: 1.75
        case .working: 1.35
        case .landed: 2.1
        case .asking, .failed: 0.98
        }
    }

    private var drop: Double {
        switch flight.phase {
        case .idle, .listening: 0.46
        case .working: -0.36
        case .landed: -0.52
        case .asking, .failed: -0.03
        }
    }
}
