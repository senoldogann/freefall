/// One thing of an answer, in its place. The place is its name: what stands above never changes while the rest is written.
struct ChatBlock: Identifiable, Hashable, Sendable {
    let id: Int
    let content: Markdown.Block
}

/// An answer as the page shows it, and the same while it is written: what is finished is read once, and only the last block again.
struct ChatText: Sendable {
    private(set) var blocks: [ChatBlock] = []
    /// So many bytes and blocks will not change any more, whatever comes.
    private var finishedBytes = 0
    private var finishedBlocks = 0

    init() {}

    /// A text that is whole.
    init(_ text: String) { blocks = Self.numbered(Self.read(text), from: 0) }

    /// `text` has to begin with what was shown before, and may still be open at its end.
    mutating func show(_ text: String) {
        let rest = finish(text)
        blocks += Self.numbered(Self.read(OpenMarkdown.closed(rest)), from: finishedBlocks)
    }

    /// The same when nothing more comes: signs that were never closed are letters like any other.
    mutating func showWhole(_ text: String) {
        let rest = finish(text)
        blocks += Self.numbered(Self.read(rest), from: finishedBlocks)
    }

    /// Takes in all blocks that are finished, and returns what is open.
    private mutating func finish(_ text: String) -> String {
        blocks.removeSubrange(finishedBlocks...)
        let open = text.utf8.dropFirst(finishedBytes)
        let cut = OpenMarkdown.finished(of: Substring(open))
        if cut > 0 {
            blocks += Self.numbered(Self.read(String(Substring(open.prefix(cut)))), from: finishedBlocks)
            (finishedBytes, finishedBlocks) = (finishedBytes + cut, blocks.count)
        }
        return String(Substring(open.dropFirst(cut)))
    }

    private static func numbered(_ contents: [Markdown.Block], from first: Int) -> [ChatBlock] { contents.enumerated().map { ChatBlock(id: first + $0.offset, content: $0.element) } }

    /// Every point is a block of its own, so that a long list is not read again with each of them.
    private static func read(_ text: String) -> [Markdown.Block] {
        Markdown.blocks(in: text).flatMap { block -> [Markdown.Block] in
            guard case let .points(points) = block else { return [block] }
            return points.map { .points([$0]) }
        }
    }
}
