import SwiftUI

/// The drop, and what becomes of it: it spreads with the voice, feeds the brush that paints a ring around it, makes room for the
/// seal, and is used up when the ring closes. If nothing comes of it, it runs down the page and dries.
struct InkStage: View {
    let flight: Flight
    @State private var isReady = InkStudio.isReady
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        ZStack {
            // a picture that is taken at once cannot wait
            if isReady || frozenTime != nil {
                Drop(flight: flight)
                Ring(flight: flight)
            } else {
                InkSketch(phase: flight.phase)
            }
            Seal(isShown: flight.phase == .asking, isStill: flight.isStill)
            InkSign(flight: flight)
        }
        .aspectRatio(1, contentMode: .fit)
        .contentShape(.circle)
        .task {
            await InkStudio.open()
            isReady = true
        }
    }
}

/// Every number has a pace of its own: the voice is quick, the drop slow, and the water goes on when the ink has come to rest.
private struct Drop: View {
    let flight: Flight
    @Environment(\.look) private var look

    var body: some View {
        let motion = look.motion, isHeard = flight.phase == .listening, isSpoiled = flight.phase == .failed
        InkFlow(value: rest, pace: flight.isPressed ? motion.quick : motion.settle) { rest in
            InkFlow(value: water, pace: motion.drift) { water in
                InkFlow(value: flight.level, pace: isHeard ? Motion.voice : motion.settle) { voice in
                    InkFlow(value: flight.level, pace: motion.settle) { echo in
                        InkFlow(value: isSpoiled ? 1 : 0, pace: isSpoiled ? motion.drift : motion.quick) { dryness in
                            let pressure = rest + 26 * voice
                            // the direction matters only to fingers
                            InkSoakPicture(soak: InkSoak(pressure: Float(pressure), water: Float(water + 20 * echo), dryness: Float(dryness), time: pressure > 0 ? flight.time : 0))
                        }
                    }
                }
            }
        }
    }

    /// How far the ink is pressed out while nobody speaks.
    private var rest: Double {
        let touch: Double = flight.isPressed ? 6 : 0
        return switch flight.phase {
        case .idle: touch
        case .listening: 1.5
        case .working: -52 - 30 * (1 - flight.altitude)
        // used up, but under a finger the next drop comes
        case .asking: -150
        case .landed: flight.isPressed ? -104 : -150
        case .failed: 6 + touch
        }
    }

    private var water: Double {
        switch flight.phase {
        case .idle: flight.isPressed ? 9 : 2
        case .listening: 4
        // where the drop was, the paper stays wet
        case .working, .asking: 0
        case .landed: -150
        case .failed: 9
        }
    }
}

private struct Ring: View {
    let flight: Flight
    @Environment(\.look) private var look

    var body: some View {
        InkFlow(value: painted, pace: look.motion.settle) { painted in
            if flight.phase == .working, !flight.isStill { InkAhead(painted: painted, time: flight.time) }
            InkFlow(value: wetness, pace: flight.phase == .landed || flight.phase == .failed ? look.motion.drift : look.motion.quick) { wetness in
                let round = InkRound(painted: Float(painted), wetness: Float(wetness))
                if round.isSeen { InkRoundPicture(round: round) }
            }
        }
    }

    /// The way down is the way round.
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
        // only a trace of water is left
        case .failed: -1.15
        }
    }
}

/// What a touch does, or that it is done: left white in the drop, and written into the ring once it is closed.
private struct InkSign: View {
    let flight: Flight
    @Environment(\.look) private var look

    var body: some View {
        ZStack {
            switch flight.phase {
            case .idle: KitPhaseSign(flight: flight, scale: 0.19, ink: .ground).transition(.opacity)
            case .landed: KitPhaseSign(flight: flight, scale: 0.26).transition(.opacity)
            case .listening, .working, .asking, .failed: EmptyView()
            }
        }
        .animation(look.motion.quick, value: flight.phase)
    }
}

private struct Seal: View {
    let isShown: Bool
    let isStill: Bool
    @Environment(\.look) private var look

    var body: some View {
        // pressed onto the paper from above
        let press: AnyTransition = isStill ? .opacity : .scale(scale: 1.18).combined(with: .opacity)
        Fitted { side in
            if isShown { InkSeal().frame(width: side * 0.44, height: side * 0.44).rotationEffect(.degrees(-5)).transition(press) }
        }
        .animation(look.motion.quick, value: isShown)
    }
}
