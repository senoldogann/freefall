import Looks
import LooksStudio
import SwiftUI

/// The main screen in moments in which every part has something to show, laid out once for all tests that ask.
@MainActor
enum Moments {
    static let camera = Result { try Camera() }

    static func state(_ phase: Phase) -> HomeState {
        var state = Samples.home(phase)
        state.needsPermission = true
        state.notices = [.noMac, .fullTrust(end: Language.now == .turkish ? "sen bitirene kadar" : "until you end it")]
        return state
    }

    /// On the owner's phone.
    static func parts(_ look: Look, _ phase: Phase, _ textSize: DynamicTypeSize) throws -> [HomePart: [CGRect]] { try parts(look, phase, textSize, .large) }

    static func parts(_ look: Look, _ phase: Phase, _ textSize: DynamicTypeSize, _ model: Model) throws -> [HomePart: [CGRect]] {
        let key = Key(language: .now, look: look.id, phase: phase, textSize: textSize, model: model)
        if let known = known[key] { return known }
        try Fonts.register()
        let parts = Survey.parts(of: state(phase), wearing: Taste(look: look.id, family: nil, size: .system), at: textSize, on: model)
        known[key] = parts
        return parts
    }

    private struct Key: Hashable {
        let language: Language
        let look: Look.ID
        let phase: Phase
        let textSize: DynamicTypeSize
        let model: Model
    }

    private static var known: [Key: [HomePart: [CGRect]]] = [:]

    /// Every text has to fit in both languages.
    static func inEachLanguage(_ check: () throws -> Void) rethrows {
        for language in [Language.turkish, .english] { try Language.$rehearsed.withValue(language, operation: check) }
    }
}
