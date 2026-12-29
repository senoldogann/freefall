import Foundation
import FreefallHere
import Looks

extension OwnMind.Engine {
    /// The one inside this app (`engine/`).
    static var here: Self { Self(
        check: { provider, key in
            let line = await withCheckedContinuation { answer in
                let context = Unmanaged.passRetained(Waiting(answer))
                let isAsked = key.withUnsafeBytes { freefall_here_models(provider.rawValue, $0.bindMemory(to: UInt8.self).baseAddress, $0.count, Language.now.rawValue, tell, context.toOpaque()) }
                // otherwise nobody is ever told
                if !isAsked { context.takeRetainedValue().answer.resume(returning: "") }
            }
            return OwnMind.Answer(line: line)
        },
        keep: { provider, key in key.withUnsafeBytes { freefall_here_key(provider.rawValue, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) } },
        drop: { _ = freefall_here_key(nil, nil, 0) },
        spent: { let cents = freefall_here_spent(); return cents < 0 ? nil : Int(cents) },
        trouble: {
            var line = ""
            let isTold = withUnsafeMutablePointer(to: &line) { line in
                freefall_here_trouble({ told, line in
                    guard let told, let line else { return }
                    line.assumingMemoryBound(to: String.self).pointee = String(cString: told)
                }, line)
            }
            return isTold ? OwnKeyState.Trouble(ofRequest: line) : nil
        }
    ) }
}

extension OwnKeyState.Trouble {
    private struct Line: Decodable {
        let kind: String
        let status: Int?
    }

    /// Of what a request ran into, only that which stays until the owner does something about it. A server that is busy, or no network, is over by the time he reads it.
    init?(ofRequest line: String) {
        guard let told = try? JSONDecoder().decode(Line.self, from: Data(line.utf8)) else { return nil }
        switch (told.kind, told.status) {
        case ("status", 401), ("status", 403): self = .refused
        case ("no_credit", _): self = .noCredit
        case ("limit", _): self = .other(localized("Hesabındaki kullanım sınırı dolmuş. Ayarlar'da Beyin sayfasından başka birini seç."))
        default: return nil
        }
    }
}

extension OwnMind.Answer {
    private struct Line: Decodable {
        let type: String
        let models: [String]?
        let efforts: [String: [String]]?
        let kind: String?
        let status: Int?
        let text: String?
    }

    /// The one line that the engine answers with.
    init(line: String) {
        guard let told = try? JSONDecoder().decode(Line.self, from: Data(line.utf8)) else { self = .refused(.other(localized("Anahtarı kontrol edemedim, bu benden kaynaklanıyor. Biraz sonra yeniden dene."))); return }
        if told.type == "models", let models = told.models {
            self = .models(models, (told.efforts ?? [:]).mapValues { $0.compactMap(ThinkingEffort.init) })
            return
        }
        self = switch (told.kind, told.status) {
        case ("status", 401), ("status", 403): .refused(.refused)
        case ("no_credit", _): .refused(.noCredit)
        case ("unreachable", _): .refused(.offline)
        default: .refused(.other(told.text ?? localized("Anahtarı kontrol edemedim. Biraz sonra yeniden dene.")))
        }
    }
}

/// Is answered once, from a thread of the engine.
private final class Waiting: Sendable {
    let answer: CheckedContinuation<String, Never>
    init(_ answer: CheckedContinuation<String, Never>) { self.answer = answer }
}

/// Belongs to no actor: Swift ends an app in which a thread of the engine calls something of the main actor.
private nonisolated func tell(_ line: UnsafePointer<CChar>?, _ context: UnsafeMutableRawPointer?) {
    guard let context else { return }
    Unmanaged<Waiting>.fromOpaque(context).takeRetainedValue().answer.resume(returning: line.map { String(cString: $0) } ?? "")
}
