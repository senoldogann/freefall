import Foundation
import Looks

/// A request that takes several steps, as the Mac tells about it whenever something changes. The Mac keeps it, so it goes on
/// after the app or the connection was gone.
struct Job: Decodable, Equatable {
    let id: String
    let request: String
    let steps: [JobStep]
    /// What is being done right now, "2/5 · Takvim".
    let progress: String?
    /// What the owner has to do or to decide before it goes on.
    let need: Inquiry?

    /// 1 is the top of the jump, 0 the ground. Here it is known how far down it is.
    var altitude: Double { steps.isEmpty ? 0 : 1 - Double(steps.count { $0.state.isOver }) / Double(steps.count) }

    var hasJustBegun: Bool { need == nil && steps.count > 1 && !steps.contains { $0.state.isOver } }
}
