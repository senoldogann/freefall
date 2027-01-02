/// Lets an answer appear word by word, however it arrives. Every piece is spread over the time until the next one usually comes, so that a slow stream flows
/// and a large piece is caught up with soon.
///
/// Written after `StreamingPacer` of react-native-enriched-markdown (MIT, see NOTICE.md), which T3 Code uses. Only the longest delay is shorter: 0.3 s and not 1.
/// Lengths are bytes of UTF-8, times are seconds of any clock that only goes forward.
struct StreamPacer {
    /// Nothing appears later than this after it has arrived.
    static let longestDelay = 0.3
    /// A word that has not ended is shown after this time without its rest.
    private static let patience = 0.5
    /// What still waits at the end appears within this time.
    private static let drain = 0.2
    /// How long the second piece is spread, when nobody knows yet how fast they come.
    private static let firstSpread = 0.05

    private var bytes: [UInt8] = []
    /// Up to where the text is shown from a time on.
    private var steps: [(end: Int, time: Double)] = []
    /// What all steps before `steps` have shown.
    private var shown = 0
    /// Where the words begin that have no step yet, and since when they wait.
    private var tail = 0
    private var tailSince: Double?
    private var lastArrival: Double?
    private var gap: Double?

    /// `text` is the whole of it so far, and begins with what was received before.
    mutating func receive(_ text: String, at time: Double) {
        let before = bytes.count, isFirst = bytes.isEmpty
        bytes.append(contentsOf: text.utf8.dropFirst(before))
        guard bytes.count > before else { return }
        if let lastArrival {
            let now = min(max(time - lastArrival, 0), 1)
            gap = gap.map { $0 * 0.7 + now * 0.3 } ?? now
        }
        lastArrival = time
        let passed = steps.prefix { $0.time <= time }
        if let last = passed.last { shown = last.end }
        steps.removeFirst(passed.count)
        if steps.isEmpty, let tailSince, time - tailSince >= Self.patience { (shown, tail) = (before, before) }
        let lastWaiting = steps.last?.time ?? time, hadTail = tail < before, oldTail = tail
        addSteps()
        if tail == bytes.count { tailSince = nil } else if !hadTail || tail > oldTail { tailSince = time }
        schedule(from: time, until: isFirst ? time : min(max(time + (gap ?? Self.firstSpread), lastWaiting), time + Self.longestDelay))
    }

    /// Nothing more comes.
    mutating func finish(at time: Double) {
        let last = max(steps.last?.time ?? time, time)
        if tail < bytes.count { steps.append((bytes.count, .infinity)) }
        (tail, tailSince) = (bytes.count, nil)
        schedule(from: time, until: min(last, time + Self.drain))
    }

    /// How many bytes are to be seen at this time. They never end within a letter.
    func revealed(at time: Double) -> Int {
        if let tailSince, steps.allSatisfy({ $0.time <= time }), time - tailSince >= Self.patience { return bytes.count }
        return steps.last { $0.time <= time }?.end ?? shown
    }

    func isWaiting(at time: Double) -> Bool { revealed(at: time) < bytes.count }

    private mutating func addSteps() {
        var start = tail
        while start < bytes.count {
            let end = wordEnd(from: start)
            guard end < bytes.count || Self.isSpace(bytes[end - 1]) else { return }
            if !isWithinTableRow(start, end), !Self.waitsForNextWord(bytes[start..<end]) {
                steps.append((end, .infinity))
                tail = end
            }
            start = end
        }
    }

    /// Spreads what still waits evenly, the first of it at once.
    private mutating func schedule(from: Double, until: Double) {
        let waiting = steps.indices.filter { steps[$0].time > from }
        for (place, index) in waiting.enumerated() { steps[index].time = from + (until - from) * Double(place) / Double(waiting.count) }
    }

    /// Where the word ends that begins there, with the spaces after it.
    private func wordEnd(from start: Int) -> Int {
        let letters = bytes[start...].firstIndex(where: Self.isSpace) ?? bytes.count
        return bytes[letters...].firstIndex { !Self.isSpace($0) } ?? bytes.count
    }

    /// A row of a table comes as a whole, with the end of its line.
    private func isWithinTableRow(_ start: Int, _ end: Int) -> Bool {
        guard !bytes[start..<end].contains(UInt8(ascii: "\n")) else { return false }
        let line = bytes[..<start].lastIndex(of: UInt8(ascii: "\n")).map { $0 + 1 } ?? 0
        return bytes[line...].first { !Self.isSpace($0) } == UInt8(ascii: "|")
    }

    private static func isSpace(_ byte: UInt8) -> Bool { byte <= 0x20 }

    /// Signs that say nothing before the next word is there: "-", "1.", "##".
    private static func waitsForNextWord(_ word: ArraySlice<UInt8>) -> Bool {
        guard !word.contains(UInt8(ascii: "\n")) else { return false }
        let signs = word.prefix { !isSpace($0) }
        let isLetter = { (byte: UInt8) in byte >= 0x80 || (UInt8(ascii: "a")...UInt8(ascii: "z")).contains(byte | 0x20) }
        let isDigit = { (byte: UInt8) in (UInt8(ascii: "0")...UInt8(ascii: "9")).contains(byte) }
        guard !signs.contains(where: isLetter) else { return false }
        guard signs.contains(where: isDigit) else { return true }
        return signs.count > 1 && signs.dropLast().allSatisfy(isDigit) && [UInt8(ascii: "."), UInt8(ascii: ")")].contains(signs.last)
    }
}
