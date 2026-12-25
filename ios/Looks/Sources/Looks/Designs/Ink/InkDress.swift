import SwiftUI

/// The colours of the look for parts of the page that are set differently from the rest.
enum InkDress: String {
    /// Words without a box, on the bare paper.
    case bare
    /// The same with the letters of the answer that stands on the seal's colour.
    case answering
    /// In a frame of the seal's colour, for what the owner should see to.
    case marked
    /// With a button in the colour of the seal.
    case sealed

    fileprivate func colors(of palette: Palette) -> Palette {
        let clear = Swatch(light: Shade(0, opacity: 0), dark: Shade(0, opacity: 0))
        let vermilion = Swatch(light: 0xB42C16, dark: 0xF4806A, lightContrast: 0x8F1D0B, darkContrast: 0xFFA999)
        return switch self {
        case .bare: palette.with(card: clear, line: clear, signalText: palette.signalText, deep: clear, onDeep: palette.ink)
        case .answering: palette.with(card: clear, line: clear, signalText: palette.signalText, deep: clear, onDeep: palette.onSignal)
        case .marked: palette.with(card: clear, line: vermilion, signalText: vermilion, deep: palette.deep, onDeep: palette.onDeep)
        case .sealed: palette.with(card: palette.card, line: palette.line, signalText: palette.signalText, deep: Swatch(light: 0xC2331C, dark: 0xC2331C, lightContrast: 0xA92410, darkContrast: 0xA92410), onDeep: palette.onDeep)
        }
    }
}

extension View {
    /// Everything inside wears the look in other colours.
    func dressed(_ dress: InkDress) -> some View {
        transformEnvironment(\.look) { look in look = look.set(as: dress.rawValue, palette: dress.colors(of: look.palette), type: look.type) }
    }

    /// The more there is to read, the smaller it is set. Very large letters are all of one size, or long words would break.
    func set(for text: String, in size: DynamicTypeSize) -> some View {
        let cut = switch text.count {
        case _ where size.isAccessibilitySize: Cut(.paper, .headline, .semibold).tracked(-0.6)
        case ...64: Cut(.paper, .largeTitle, .semibold)
        case ...130: Cut(.paper, .title, .semibold)
        default: Cut(.paper, .title2, .regular)
        }
        return transformEnvironment(\.look) { look in look = look.set(as: "\(cut.style)", palette: look.palette, type: .ink(sentence: cut)) }
    }
}

private extension Look {
    /// With a name of its own, because two looks of one name count as the same, and SwiftUI would pass on the first.
    func set(as part: String, palette: Palette, type: TypeStyle) -> Look {
        Look(id: ID(rawValue: "\(id.rawValue).\(part)"), name: name, motto: motto, palette: palette, type: type, corners: corners, motion: motion, glyphs: glyphs, surface: surface, titleBar: titleBar, scheme: scheme, drawing: drawing)
    }
}

private extension Palette {
    func with(card: Swatch, line: Swatch, signalText: Swatch, deep: Swatch, onDeep: Swatch) -> Palette {
        Palette(ground: ground, page: page, card: card, lock: lock, quiet: quiet, line: line, ink: ink, soft: soft, signal: signal, onSignal: onSignal, signalText: signalText, alert: signalText, deep: deep, onDeep: onDeep)
    }
}
