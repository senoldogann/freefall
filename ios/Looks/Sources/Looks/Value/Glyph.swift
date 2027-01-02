/// Every sign of the app, the Dynamic Island and the lock screen. Drawn by tools/looks/glyphs.py in each `GlyphSet`.
public enum Glyph: String, CaseIterable, Hashable, Codable, Sendable {
    // what Freefall is doing
    case microphone, wave, down, question, check, exclamation, warning
    // what can be done
    case stop, send, again, open, close, plus, minus, forward, search, play, pause, trash, pencil, keyboard, history, copy, unfold, fold
    // time and places
    case alarm, timer, clock, snooze, calendar, list, weather, place
    // trust
    case lock, unlock, shield, key, person, hand, eye
    // settings
    case gear, brain, memory, voice, palette, button, camera, switches, phone, mac, bolt, globe
    // what is in the vault
    case vault, house, car, shirt
    /// What can be added to a request.
    case picture, file
    /// Chats, their groups, and the models that he likes best.
    case chat, compose, more, folder, star, starOutline
    /// The way back from a chat, and the picture of its steps.
    case back, route

    func name(in set: GlyphSet) -> String { "\(set.rawValue).\(rawValue)" }
}

/// Both sets are bold and complete, and follow the size and the weight of text.
public enum GlyphSet: String, CaseIterable, Hashable, Sendable {
    /// Solid shapes, from Phosphor.
    case phosphor
    /// Heavy lines, from Lucide.
    case lucide
}
