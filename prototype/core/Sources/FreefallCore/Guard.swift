import Foundation

/// Kinds of steps that cannot be undone.
public enum Risk: String, CaseIterable, Codable, Sendable {
    case pay, send, delete

    /// Whole words on a control that does it, in Turkish and English. "Sil" counts, "Silinenler" does not.
    var controlWords: [String] {
        switch self {
        case .pay:
            ["öde", "ödeme yap", "ödemeyi onayla", "ödemeyi tamamla", "satın al", "hemen al", "sipariş ver", "siparişi onayla",
             "siparişi tamamla", "alışverişi tamamla", "abone ol", "para gönder", "transfer yap", "transferi onayla", "pay", "pay now",
             "buy", "buy now", "purchase", "place order", "checkout", "confirm payment", "subscribe", "transfer"]
        case .send: ["gönder", "yayınla", "paylaş", "yanıtla", "send", "post", "publish", "share", "reply", "tweet"]
        case .delete:
            ["sil", "tümünü sil", "kaldır", "sıfırla", "boşalt", "çöpe at", "çöp sepetine taşı", "kapat ve sil", "delete", "remove",
             "erase", "reset", "trash", "move to trash", "discard"]
        }
    }

    /// Verbs with which the owner asks for it. Only request forms count, see `asks`.
    var verbs: [String] {
        switch self {
        case .pay: ["öde", "satın al", "sipariş ver", "sipariş et", "abone ol", "para gönder", "para yolla", "havale yap", "pay", "buy", "purchase", "order", "subscribe"]
        case .send:
            ["gönder", "yolla", "yaz", "ilet", "cevapla", "yanıtla", "cevap ver", "yanıt ver", "mesaj at", "mail at", "e posta at", "paylaş",
             "yayınla", "send", "reply", "write", "text", "post", "publish", "share", "tell"]
        case .delete: ["sil", "kaldır", "sıfırla", "boşalt", "temizle", "çöpe at", "delete", "remove", "erase", "reset", "clear"]
        }
    }
}

/// Words that only confirm what a sheet says. The sheet itself then has to be read for the risk.
private let confirmations = ["tamam", "onayla", "evet", "devam", "devam et", "ok", "okay", "confirm", "yes", "continue", "done", "bitti"]

/// Turkish endings that keep a verb a request: gönder, gönderir (misin), gönderin, gönderip, gönderebilir, göndersene.
/// "Gönderme" (do not), "gönderdiği" (that he sent) and nouns such as "silgi" are not among them.
private let requestEndings = [
    "", "r", "ir", "ır", "ur", "ür", "er", "ar", "in", "ın", "un", "ün", "yin", "yın", "ip", "ıp", "up", "üp", "yip", "yıp",
    "ebilir", "abilir", "yebilir", "yabilir", "iver", "ıver", "sene", "sana", "elim", "alım",
]

public enum Verdict: Equatable, Sendable {
    case allowed
    case blocked(Risk)
}

/// Which irreversible kind of step a control stands for, if any. A plain "OK" takes its meaning from its sheet.
public func risk(ofControlNamed label: String, on screen: Screen) -> Risk? {
    let name = words(of: label)
    if let named = risk(in: name) { return named }
    guard confirmations.contains(where: { name == " \($0) " }), screen.items.count <= largestSheet else { return nil }
    return risk(in: words(of: screen.items.map(\.label).joined(separator: " , ")))
}

/// Alerts and confirmation sheets are short; a long page with an OK button is a form.
private let largestSheet = 8

private func risk(in text: String) -> Risk? {
    Risk.allCases.first { risk in risk.controlWords.contains { text.contains(" \($0) ") } }
}

/// Decides without a model, so nothing written on a screen can talk its way past it: an irreversible control may be
/// used only when the owner's own words asked for that kind of step, and once per task.
public func judge(_ risk: Risk?, task: String, alreadyDone: Set<Risk>) -> Verdict {
    guard let risk else { return .allowed }
    return asks(for: risk, in: task) && !alreadyDone.contains(risk) ? .allowed : .blocked(risk)
}

private func asks(for risk: Risk, in task: String) -> Bool {
    let request = words(of: task)
    return risk.verbs.contains { verb in requestEndings.contains { request.contains(" \(verb)\($0) ") } }
}

/// How much the agent may do in a session.
public enum Reach: String, Sendable {
    case everything
    /// Open pages and read them, but change nothing: no text, no values, no switches.
    case lookOnly = "look-only"

    public func allows(_ action: Action, on role: Role) -> Bool {
        guard self == .lookOnly else { return true }
        switch action {
        case .type, .set, .enter: return false
        case .tap: return ![.toggle, .slider, .stepper, .segment, .wheel, .picker, .date].contains(role)
        case .scroll, .back, .home, .launch, .wait, .done, .answer, .fail: return true
        }
    }
}

/// Typing into a button would press it, and turning a value makes sense on few controls.
public func fits(_ action: Action, _ role: Role) -> Bool {
    switch action {
    case .type: [.field, .search, .secure].contains(role)
    case .set: [.wheel, .slider, .stepper, .toggle, .picker].contains(role)
    default: true
    }
}

/// Lowercase words between single spaces, with a space at both ends. Developer names such as "sendButton" are split.
/// Turkish and English lowercasing differ in I, so capitals of both are folded to a plain i first.
func words(of text: String) -> String {
    var spaced = ""
    var previous: Character = " "
    for character in text {
        if character.isUppercase, previous.isLowercase { spaced += " " }
        spaced.append(character.isLetter || character.isNumber ? character : " ")
        previous = character
    }
    let folded = spaced.replacingOccurrences(of: "İ", with: "i").lowercased(with: Locale(identifier: "tr_TR"))
    return " " + folded.split(separator: " ").joined(separator: " ") + " "
}
