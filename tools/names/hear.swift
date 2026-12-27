import AVFoundation
import Speech

// hearall files...   every final piece with its alternatives: name \t piece;piece  where a piece is  confidence|first|second|...
@main struct HearAll {
    static func main() async throws {
        guard let locale = await DictationTranscriber.supportedLocale(equivalentTo: Locale(identifier: "tr-TR")) else { return }
        for path in CommandLine.arguments.dropFirst() {
            let transcriber = DictationTranscriber(locale: locale, contentHints: [.shortForm], transcriptionOptions: [], reportingOptions: [.volatileResults, .alternativeTranscriptions], attributeOptions: [.transcriptionConfidence])
            let analyzer = SpeechAnalyzer(modules: [transcriber])
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
            async let heard = transcriber.results.reduce(into: [CMTime: String]()) { pieces, result in
                let sure = result.text.runs.compactMap(\.transcriptionConfidence).min() ?? 0
                pieces[result.range.start] = ([String(format: "%.2f", sure)] + result.alternatives.map { String($0.characters) }).joined(separator: "|")
            }
            if let end = try await analyzer.analyzeSequence(from: file) { try await analyzer.finalizeAndFinish(through: end) } else { await analyzer.cancelAndFinishNow() }
            let pieces = try await heard.sorted { $0.key < $1.key }.map(\.value)
            print("\((path as NSString).lastPathComponent)\t\(pieces.joined(separator: ";"))")
        }
    }
}
