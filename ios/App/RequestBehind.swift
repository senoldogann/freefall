import Foundation
import Looks
import Reflex

/// A request that goes on while the owner says, writes or hears something else. What happens to it stands in its chat, and nothing of it is said aloud meanwhile.
struct RequestBehind: Equatable {
    let errand: Errand
    /// What he would read of it now.
    var status: String
    var doing: Doing?
    var steps: Int
    /// What it asks. He is shown that as soon as he wants nothing else.
    var inquiry: Inquiry?
    /// The job that it has become, or with which it goes on. A job of the Mac goes on by itself and never stands here.
    var job: Job?
    /// Whether a Mac may have it already, and whether it has done anything for it.
    var wasSent: Bool
    var wasTaken: Bool
    /// He has said it and not written it.
    let wasSpoken: Bool

    var id: String { errand.id.uuidString }
    /// Under this one it stands in its chat.
    var number: String { job?.id ?? id }

    /// What came over the line about it, as far as it changes what he would read.
    mutating func hear(_ message: FromMac) {
        if message.isWork { wasTaken = true }
        switch message.type {
        case .working:
            // a thought is no step on the way
            if message.doing != .thinking { steps += 1 }
            (status, doing) = (message.text ?? status, message.doing)
        case .ask: inquiry = message.inquiry ?? inquiry
        case .expired: if inquiry?.id == message.about { inquiry = nil }
        default: break
        }
    }
}

/// A request that begins when one before it is over.
struct InLine: Equatable {
    /// He may have more to say before anybody begins with it.
    var errand: Errand
    let wasSpoken: Bool
    /// The job whose card he has answered with it.
    let job: Job?

    var id: String { errand.id.uuidString }
    var number: String { job?.id ?? id }
}

/// In which chat something belongs that was said without one on the screen.
enum TalkedOf {
    /// What he says so soon after the last thing in a chat goes on there. Later it is a matter of its own, as a job or a question has a chat of its own.
    private static let patience = 300.0

    static func chat(after last: ChatSummary?, at now: Date) -> ChatSummary.ID? {
        guard let last, last.hasWorked != nil, now.timeIntervalSince(last.at) < patience else { return nil }
        return last.id
    }
}

extension Inquiry {
    /// Whether his words say no more than one of the keys does: true for a yes. Nil: whoever has asked has to hear them.
    func isAgreement(_ words: String) -> Bool? {
        if (Language.now == .turkish ? LeftBehind.meaning(of: words) : EnglishWords.meaning(of: words)) == .drop { return false }
        // so the key is called where he is to do something himself, and whether he has done it is not for the phone to say (`Gate::by_hand`)
        if ["Devam", "Continue"].contains(yes) { return nil }
        return Agreement.isPlain(words, key: yes) ? true : nil
    }

    /// Whether his words can hardly be about anything but a question. "Dur" can.
    func isAnswered(by words: String) -> Bool { isAgreement(words) == true || Agreement.isRefusal(words) }
}
