#if DEBUG
import AVFoundation
import Speech

/// Whether iOS lets its recognizer read a language model that this app has made (research_notes/2026-12-28-english-words.md). It fails without a
/// word, so the same made-up sentences are heard once without and once with it, and nothing of the owner's is.
@MainActor
enum RehearsedWords {
    /// As a voice has to read it, the word that has to come out, and how it is said (`supportedPhonemes`, tr-TR).
    private nonisolated static let sentences: [(said: String, word: String, sound: String)] = [
        ("Yarınki skeculumu göster", "schedule", "s c e dZ u 5"),
        ("Skecul'a baktın mı", "schedule", "s c e dZ u 5"),
        ("Yeni brençi sildim", "branch", "b r e n tS"),
        ("Keşi temizledim", "cache", "c e S"),
        ("Pasvörd değişti mi", "password", "p a s v 2 r t"),
        ("Token süresi doldu", "token", "t o c e n"),
    ]
    private nonisolated static let endings = [("'i", " i"), ("'ı", " M"), ("'u", " u"), ("'e", " e"), ("'a", " a"), ("'de", " d e"), ("'da", " d a"), ("'umu", " u m u")]

    /// `record` makes the speech. Tells one line for each folder, because it may depend on the place who may read it.
    static func run(record: (String) async throws -> [Float], tell: (String) -> Void) async {
        do {
            var speech: [[Float]] = []
            for sentence in sentences { speech.append(try await record(sentence.said)) }
            let locale = Locale(identifier: "tr-TR")
            tell("words: without a model \(try await heard(speech, locale, nil))")
            for (name, place) in [("support", URL.applicationSupportDirectory), ("caches", .cachesDirectory), ("temporary", .temporaryDirectory)] {
                let folder = place.appending(path: "rehearsed-words")
                try? FileManager.default.removeItem(at: folder)
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                defer { try? FileManager.default.removeItem(at: folder) }
                let start = ContinuousClock.now
                let model = SFSpeechLanguageModel.Configuration(languageModel: folder.appending(path: "lm"), vocabulary: folder.appending(path: "vocabulary"))
                let asset = folder.appending(path: "words.bin")
                try await write(locale, to: asset)
                try await SFSpeechLanguageModel.prepareCustomLanguageModel(for: asset, configuration: model, ignoresCache: true)
                let time = Int((ContinuousClock.now - start) / .milliseconds(1))
                tell("words: with a model in \(name), made in \(time) ms: \(try await heard(speech, locale, model))")
            }
        } catch {
            tell("words: broke off: \(error)")
        }
    }

    @concurrent private nonisolated static func write(_ locale: Locale, to asset: URL) async throws {
        let data = SFCustomLanguageModelData(locale: locale, identifier: "freefall.rehearsed", version: "1")
        for (word, sound) in Dictionary(sentences.map { ($0.word, $0.sound) }) { one, _ in one } {
            for (ending, rest) in [("", "")] + endings {
                data.insert(term: .init(grapheme: word + ending, phonemes: [sound + rest]))
                for frame in ["%", "yeni %", "bugünkü %", "% göster", "% oku"] { data.insert(phraseCount: .init(phrase: frame.replacing("%", with: word + ending), count: 20)) }
            }
        }
        try await data.export(to: asset)
    }

    /// How many words came out right, and what was heard.
    private static func heard(_ speech: [[Float]], _ locale: Locale, _ model: SFSpeechLanguageModel.Configuration?) async throws -> String {
        var texts: [String] = []
        for samples in speech { texts.append(try await text(of: samples, locale, model)) }
        let right = zip(texts, sentences).count { $0.lowercased(with: locale).contains($1.word) }
        return "\(right) of \(sentences.count), \(texts.joined(separator: " / "))"
    }

    private static func text(of samples: [Float], _ locale: Locale, _ model: SFSpeechLanguageModel.Configuration?) async throws -> String {
        let preset = DictationTranscriber.Preset.progressiveShortDictation
        let hints = preset.contentHints.union(model.map { [.customizedLanguage(modelConfiguration: $0)] } ?? [])
        let transcriber = DictationTranscriber(
            locale: locale, contentHints: hints, transcriptionOptions: preset.transcriptionOptions, reportingOptions: preset.reportingOptions, attributeOptions: preset.attributeOptions
        )
        guard let format = AVAudioFormat(standardFormatWithSampleRate: Speaker.rate, channels: 1),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)), let channel = buffer.floatChannelData?[0] else { return "" }
        samples.withUnsafeBufferPointer { channel.update(from: $0.baseAddress!, count: samples.count) }
        buffer.frameLength = AVAudioFrameCount(samples.count)
        let converter = try await AnalyzerInputConverter.converter(compatibleWith: [transcriber])
        let pieces = try converter.convert(buffer, at: nil) + converter.flush()
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        let reading = Task {
            var settled = ""
            for try await result in transcriber.results where result.isFinal { settled += String(result.text.characters) }
            return settled.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let (stream, input) = AsyncStream<AnalyzerInput>.makeStream()
        for piece in pieces { input.yield(piece) }
        input.finish()
        try await analyzer.start(inputSequence: stream)
        try await analyzer.finalizeAndFinishThroughEndOfInput()
        return try await reading.value
    }
}
#endif
