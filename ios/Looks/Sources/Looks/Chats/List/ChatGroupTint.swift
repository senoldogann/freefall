import SwiftUI

public extension ChatGroup.Tint {
    /// Readable as a sign on the ground, page and card of every look, by day and by night.
    var swatch: Swatch {
        switch self {
        case .green: Swatch(light: 0x0E6B40, dark: 0x4ADE80, lightContrast: 0x084F2E, darkContrast: 0x7CF0A4)
        case .blue: Swatch(light: 0x1A56C4, dark: 0x5EA2FF, lightContrast: 0x103C94, darkContrast: 0x8CC0FF)
        case .amber: Swatch(light: 0x8C4B00, dark: 0xFFB830, lightContrast: 0x663600, darkContrast: 0xFFD466)
        case .red: Swatch(light: 0xB81D32, dark: 0xFF6B73, lightContrast: 0x8A1022, darkContrast: 0xFF999E)
        case .pink: Swatch(light: 0xB01C67, dark: 0xF472B6, lightContrast: 0x82104B, darkContrast: 0xF9A8D4)
        case .violet: Swatch(light: 0x6236C2, dark: 0xB088FF, lightContrast: 0x452096, darkContrast: 0xCEB5FF)
        case .teal: Swatch(light: 0x0A6872, dark: 0x38D4DC, lightContrast: 0x054B52, darkContrast: 0x72E6EC)
        case .grey: Swatch(light: 0x4E5460, dark: 0xA6AEBC, lightContrast: 0x353A44, darkContrast: 0xC8CFD9)
        }
    }

    var name: String {
        switch self {
        case .green: localized("Yeşil")
        case .blue: localized("Mavi")
        case .amber: localized("Kehribar")
        case .red: localized("Kırmızı")
        case .pink: localized("Pembe")
        case .violet: localized("Mor")
        case .teal: localized("Turkuaz")
        case .grey: localized("Gri")
        }
    }

    func color(in colors: Colors) -> Color {
        swatch.shade(colors.scheme, colors.contrast).color
    }
}

public extension ChatGroup {
    /// Signs of `Glyph` that stand for a thing, for the owner to pick for a group.
    static let glyphs: [Glyph] = [
        .folder, .house, .car, .shirt, .calendar, .list, .weather, .place,
        .clock, .alarm, .timer, .brain, .memory, .globe, .bolt, .phone,
        .mac, .camera, .picture, .file, .key, .lock, .shield, .person,
        .palette, .voice, .vault, .pencil, .chat, .star, .hand, .eye,
    ]
}
