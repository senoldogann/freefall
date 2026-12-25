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
        state.notices = [.noMac, .fullTrust(end: "sen bitirene kadar")]
        return state
    }

    static func parts(_ look: Look, _ phase: Phase, _ textSize: DynamicTypeSize) throws -> [HomePart: [CGRect]] {
        let key = Key(look: look.id, phase: phase, textSize: textSize)
        if let known = known[key] { return known }
        try Fonts.register()
        let parts = Survey.parts(of: state(phase), wearing: Taste(look: look.id, family: nil, size: .system), at: textSize)
        known[key] = parts
        return parts
    }

    private struct Key: Hashable {
        let look: Look.ID
        let phase: Phase
        let textSize: DynamicTypeSize
    }

    private static var known: [Key: [HomePart: [CGRect]]] = [:]
}
