/// Every sign of the app, the Dynamic Island and the lock screen. Drawn by tools/looks/glyphs.py in each `GlyphSet`.
public enum Glyph: String, CaseIterable, Hashable, Sendable {
    // what Freefall is doing
    case microphone, wave, down, question, check, exclamation, warning
    // what can be done
    case stop, send, again, undo, open, close, plus, minus, forward, search, play, pause, trash, pencil, keyboard, history, copy, unfold, fold
    // time and places
    case alarm, timer, clock, snooze, bell, calendar, list, weather, place
    // trust
    case lock, unlock, shield, key, person, hand, eye
    // settings
    case gear, brain, memory, voice, palette, textSize, button, camera, switches, phone, mac, link, bolt, globe, battery
    // what is in the vault
    case vault, card, bank, face, house, car, shirt, basket

    func name(in set: GlyphSet) -> String { "\(set.rawValue).\(rawValue)" }
}

/// Both sets are bold and complete, and follow the size and the weight of text.
public enum GlyphSet: String, CaseIterable, Hashable, Sendable {
    /// Solid shapes, from Phosphor.
    case phosphor
    /// Heavy lines, from Lucide.
    case lucide
}
