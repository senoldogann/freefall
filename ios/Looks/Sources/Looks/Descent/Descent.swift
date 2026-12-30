import Foundation

/// A request from his last word to its end, as it is drawn for him to look at and to show to others.
public struct Descent: Equatable, Sendable {
    public struct Moment: Equatable, Sendable {
        public enum Kind: Sendable { case said, step, asked, yes, no, landed, failed }

        /// Seconds since his last word.
        public let at: Double
        public let what: String
        /// What there is to it. Empty where nothing is.
        public let more: String
        public let kind: Kind

        public init(at: Double, what: String, more: String, kind: Kind) {
            self.at = at
            self.what = what
            self.more = more
            self.kind = kind
        }
    }

    /// What he said.
    public let said: String
    /// In their order, his last word first and the end last.
    public let moments: [Moment]
    /// When somebody was thinking, in seconds since his last word.
    public let thoughts: [ClosedRange<Double>]
    public let steps: Int

    public init(said: String, moments: [Moment], thoughts: [ClosedRange<Double>], steps: Int) {
        self.said = said
        self.moments = moments
        self.thoughts = thoughts
        self.steps = steps
    }

    /// How long all of it took.
    var total: Double { moments.last?.at ?? 0 }
    var questions: Int { moments.count { $0.kind == .asked } }

    /// "26,6", and from a hundred seconds on without the tenth, which nobody reads there.
    static func seconds(_ seconds: Double, in language: Language) -> String {
        seconds.formatted(.number.precision(.fractionLength(seconds < 100 ? 1 : 0)).grouping(.never).locale(language.locale))
    }

    /// What stands below the ground, from left to right.
    func sums(in language: Language) -> [String] {
        let isTurkish = language == .turkish
        let count = { (number: Int, turkish: String, one: String, many: String) in "\(number) \(isTurkish ? turkish : number == 1 ? one : many)" }
        let thoughts = count(thoughts.count, "düşünce", "thought", "thoughts"), steps = count(steps, "adım", "step", "steps")
        let time = "\(Self.seconds(total, in: language)) \(isTurkish ? "saniye" : "seconds")"
        return [time] + (self.thoughts.isEmpty ? [] : [thoughts]) + [steps] + (questions == 0 ? [] : [count(questions, "soru", "question", "questions")])
    }
}

extension Descent.Moment.Kind {
    /// What everybody looks for first.
    var isLoud: Bool {
        switch self {
        case .said, .asked, .landed, .failed: true
        case .step, .yes, .no: false
        }
    }
}

/// Where everything stands in the picture, in points. Time runs downwards: as long as something took, so far it falls.
struct DescentPlan {
    static let size = CGSize(width: 440, height: 956)
    /// Where he has spoken, and where the ground is.
    static let sky = 214.0, ground = 852.0
    /// The words begin here, and so wide they may be.
    static let words = 222.0, wordsWidth = 196.0
    /// So much room the words of a moment take, with a second line and without one.
    private static let tall = 45.0, short = 31.0
    /// So far apart two seconds have to stand to be read.
    static let digits = 13.0

    /// The height of the words of each moment, so that none stands on another.
    let labels: [Double]
    /// The moments whose second stands beside the fall. Of several that are too close to each other it is the end, his word or the question.
    let timed: Set<Int>
    private let total: Double

    init(_ descent: Descent) {
        total = max(descent.total, 0.1)
        let moments = descent.moments, total = total
        // how much room all the words above each moment take
        let above = moments.dropLast().reduce(into: [0.0]) { $0.append($0[$0.count - 1] + ($1.more.isEmpty ? Self.short : Self.tall)) }
        // without that room the heights only must not go back. Those that would are put together at the middle of where they belong
        var groups: [(sum: Double, count: Int)] = []
        for (moment, room) in zip(moments, above) {
            groups.append((Self.height(of: moment.at / total) - room, 1))
            while let last = groups.last, let before = groups.dropLast().last, before.sum / Double(before.count) > last.sum / Double(last.count) {
                groups.removeLast(2)
                groups.append((before.sum + last.sum, before.count + last.count))
            }
        }
        let lowest = Self.ground - 24 - (above.last ?? 0)
        labels = zip(groups.flatMap { Array(repeating: $0.sum / Double($0.count), count: $0.count) }, above).map { max(min($0, lowest), Self.sky) + $1 }
        let inOrder = moments.indices.reversed().filter { moments[$0].kind.isLoud } + moments.indices.filter { !moments[$0].kind.isLoud }
        timed = inOrder.reduce(into: []) { timed, at in
            let height = Self.height(of: moments[at].at / total)
            if timed.allSatisfy({ abs(Self.height(of: moments[$0].at / total) - height) >= Self.digits }) { timed.insert(at) }
        }
    }

    private static func height(of share: Double) -> Double { sky + share * (ground - sky) }

    /// Where he is at this second. The fall drifts from side to side, whether it took five seconds or three minutes.
    func point(at second: Double) -> CGPoint {
        let share = min(max(second / total, 0), 1), drift = share * 26.6
        return CGPoint(x: 128 + 34 * sin(drift / 3.1) + 10 * sin(drift / 1.13), y: Self.height(of: share))
    }
}
