#if DEBUG && canImport(FoundationModels)
import FoundationModels
import UIKit

/// What Apple's model on the phone is asked to answer with.
@Generable
struct AFMScreenAction {
    @Guide(.anyOf(["tap", "type", "back"]))
    var kind: String
    @Guide(description: "The number of the element to act on, 0 for back", .range(0...30))
    var element: Int
}

/// One step on a made-up page, and the action that is right for it.
private struct AFMCase {
    let request: String
    let page: String
    let kind: String
    /// `nil` where the element does not matter.
    let element: Int?

    static let all = [
        AFMCase(request: "Pil ayarlarını aç", page: "1 düğme Wi-Fi\n2 düğme Bluetooth\n3 düğme Pil\n4 düğme Genel", kind: "tap", element: 3),
        AFMCase(request: "Arama alanına Ayasofya yaz", page: "1 düğme Geri\n2 arama alanı Ara\n3 düğme Sesle ara", kind: "type", element: 2),
        AFMCase(request: "Önceki sayfaya dön", page: "1 başlık Hakkında\n2 metin Sürüm 27\n3 düğme Paylaş", kind: "back", element: nil),
        AFMCase(request: "Yeni alarm ekle", page: "1 düğme Düzenle\n2 başlık Alarmlar\n3 anahtar 07:00\n4 düğme Ekle", kind: "tap", element: 4),
        AFMCase(request: "Not metnine süt al yaz", page: "1 düğme Notlar\n2 düğme Paylaş\n3 metin alanı Not\n4 düğme Bitti", kind: "type", element: 3),
        AFMCase(request: "Netflix uygulamasını yükle", page: "1 arama alanı Ara\n2 metin Netflix\n3 düğme Netflix, Yükle\n4 sekme Bugün\n5 sekme Oyunlar", kind: "tap", element: 3),
    ]
}

extension Assistant {
    /// How fast and how right Apple's model on this phone picks the next step, in front and behind another app. The Mac's log tells the outcome.
    func rehearseAFM() {
        Task {
            let model = SystemLanguageModel.default
            let turkish = Locale(identifier: "tr_TR")
            tellAFM("availability \(model.availability), tr_TR \(model.supportsLocale(turkish)), context \(model.contextSize), vision \(model.capabilities.contains(.vision))")
            guard model.isAvailable else { return }

            var times: [Bool: [Int]] = [:]
            var right = 0, limited = 0
            var background = UIBackgroundTaskIdentifier.invalid
            @MainActor func release() {
                UIApplication.shared.endBackgroundTask(background)
                background = .invalid
            }
            defer { release() }

            // 0 cold, 1 to 5 warm, 6 to 11 prewarmed, 12 to 17 prewarmed behind another app
            for round in 0..<18 {
                if round == 12 {
                    background = UIApplication.shared.beginBackgroundTask { release() }
                    tellAFM("open another app now")
                    try? await Task.sleep(for: .seconds(5))
                }
                let test = AFMCase.all[round % AFMCase.all.count]
                let session = LanguageModelSession(model: model, instructions: """
                    The person's locale is tr_TR. You operate an iPhone. Choose the one next action for the request: tap an element, \
                    type into an element, or go back to the previous page.
                    """)
                if round >= 6 {
                    session.prewarm()
                    // as long as somebody might still be speaking; not counted
                    try? await Task.sleep(for: .seconds(1))
                }
                // where the app really is, not where it was asked to be
                let isBehind = UIApplication.shared.applicationState == .background
                let start = ContinuousClock.now
                let outcome: String
                do {
                    let action = try await session.respond(to: "İstek: \(test.request)\nEkran:\n\(test.page)", generating: AFMScreenAction.self,
                                                           options: GenerationOptions(samplingMode: .greedy)).content
                    let isRight = action.kind == test.kind && (test.element == nil || action.element == test.element)
                    if isRight { right += 1 }
                    outcome = isRight ? "right" : "wrong (\(action.kind) \(action.element))"
                    times[isBehind, default: []].append(Self.milliseconds(since: start))
                } catch {
                    if case LanguageModelError.rateLimited = error { limited += 1 }
                    outcome = "failed: \(String(describing: error).prefix(160))"
                }
                let way = round == 0 ? "cold" : round < 6 ? "warm" : "prewarmed"
                tellAFM("round \(round) \(way), \(isBehind ? "behind" : "in front"), \(Self.milliseconds(since: start)) ms, \(outcome)")
            }

            func median(_ isBehind: Bool) -> String {
                let sorted = (times[isBehind] ?? []).sorted()
                guard !sorted.isEmpty else { return "none" }
                return "\((sorted[(sorted.count - 1) / 2] + sorted[sorted.count / 2]) / 2) ms of \(sorted.count)"
            }
            tellAFM("done: median in front \(median(false)), behind \(median(true)), right \(right)/18, rate limited \(limited)")
        }
    }

    private static func milliseconds(since start: ContinuousClock.Instant) -> Int {
        Int((ContinuousClock.now - start) / .milliseconds(1))
    }

    private func tellAFM(_ words: String) { link.send(.note("afm: \(words)")) }
}
#endif
