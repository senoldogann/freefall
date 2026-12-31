/// Where a talk is when something takes the sound away: a call, an alarm, Siri, another app, or headphones that are pulled out.
public enum Talk: Sendable, CaseIterable {
    /// He is saying what he wants.
    case listening
    /// The microphone is still open after an answer, and he has said nothing yet.
    case listeningOn
    case speaking
    /// Something is being done, or he is asked for his yes.
    case working
    case idle

    /// Whatever was going on ends, and nothing begins again by itself.
    public enum Cut: Sendable {
        /// Half a request is none: nothing is handed over, and he hears of it.
        case dropped
        /// Nobody listens or speaks any more. The answer stands there to be read.
        case silenced
        /// The work goes on and the question keeps its buttons; only its voice stops.
        case unspoken
        case nothing
    }

    public var whenCutOff: Cut {
        switch self {
        case .listening: .dropped
        case .listeningOn, .speaking: .silenced
        case .working: .unspoken
        case .idle: .nothing
        }
    }
}
