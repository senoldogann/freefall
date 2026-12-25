import SwiftUI

/// The drop, and what becomes of it: it spreads with the voice, feeds the brush that paints a ring around it, makes room for the
/// seal, and is used up when the ring closes. If nothing comes of it, it dries.
struct InkStage: View {
    let flight: Flight
    static let paper = InkPaper()
    static let ring = InkRing()

    var body: some View {
        ZStack {
            Drop(flight: flight, paper: Self.paper)
            Ring(flight: flight, ring: Self.ring)
            Seal(isShown: flight.phase == .asking)
        }
        .aspectRatio(1, contentMode: .fit)
        .contentShape(.circle)
    }
}

private struct Drop: View {
    let flight: Flight
    let paper: InkPaper
    @Environment(\.look) private var look

    var body: some View {
        let isHeard = flight.phase == .listening
        InkFlow(value: pressure, pace: isHeard ? Motion.voice : flight.isPressed ? look.motion.quick : look.motion.settle) { pressure in
            InkFlow(value: water, pace: isHeard ? look.motion.settle : look.motion.drift) { water in
                InkFlow(value: flight.phase == .failed ? 1 : 0, pace: flight.phase == .failed ? look.motion.drift : look.motion.quick) { dryness in
                    InkDropPicture(soak: InkSoak(pressure: Float(pressure), water: Float(water), dryness: Float(dryness), time: isHeard ? flight.time : 0), paper: paper)
                }
            }
        }
    }

    private var pressure: Double {
        let touch: Double = flight.isPressed ? 6 : 0
        return switch flight.phase {
        case .idle: touch
        case .listening: 1.5 + flight.level * 26
        case .working: -52 - 30 * (1 - flight.altitude)
        case .asking: -150
        case .landed: flight.isPressed ? -104 : -150
        case .failed: 6 + touch
        }
    }

    private var water: Double {
        switch flight.phase {
        case .idle: flight.isPressed ? 9 : 2
        case .listening: 4 + flight.level * 20
        // where the drop was, the paper stays wet
        case .working, .asking: 0
        case .landed: -150
        case .failed: 9
        }
    }
}

private struct Ring: View {
    let flight: Flight
    let ring: InkRing
    @Environment(\.look) private var look

    var body: some View {
        InkFlow(value: painted, pace: look.motion.settle) { painted in
            InkFlow(value: wetness, pace: flight.phase == .landed || flight.phase == .failed ? look.motion.drift : look.motion.quick) { wetness in
                let round = InkRound(painted: Float(painted), wetness: Float(wetness), time: flight.phase == .working && !flight.isStill ? flight.time : nil)
                if round.isSeen { InkRingPicture(round: round, ring: ring) }
            }
        }
    }

    private var painted: Double {
        switch flight.phase {
        case .idle, .listening: 0
        case .working, .asking: 0.10 + 0.76 * (1 - flight.altitude)
        case .landed: 1.1
        case .failed: 0.48
        }
    }

    private var wetness: Double {
        switch flight.phase {
        case .idle, .listening: -1.5
        case .working, .asking: 0
        case .landed: 0.3
        case .failed: -1.15
        }
    }
}

private struct Seal: View {
    let isShown: Bool
    @Environment(\.look) private var look

    var body: some View {
        Fitted { side in
            if isShown { InkSeal().frame(width: side * 0.44, height: side * 0.44).rotationEffect(.degrees(-5)).transition(.scale(1.18).combined(with: .opacity)) }
        }
        .animation(look.motion.quick, value: isShown)
    }
}
