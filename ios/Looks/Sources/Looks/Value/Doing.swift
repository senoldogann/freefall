/// What is being done while the owner waits (`mac/src/core/narrate.rs`), as a sign.
public enum Doing: String, Codable, CaseIterable, Hashable, Sendable {
    case thinking, searching, opening, pressing, writing, reading, waiting, planning, phone

    var glyph: Glyph {
        switch self {
        case .thinking: .brain
        case .searching: .globe
        case .opening: .open
        case .pressing: .hand
        case .writing: .pencil
        case .reading: .eye
        case .waiting: .clock
        case .planning: .list
        case .phone: .phone
        }
    }
}
