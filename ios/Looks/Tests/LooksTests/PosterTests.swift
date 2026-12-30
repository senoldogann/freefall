import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@Suite("The poster")
struct PosterTests {
    /// The palettes of the looks are checked for all of them; these are the other colours that parts of the poster are printed in.
    @Test("can be read in every print", arguments: PosterPrint.all, Variant.allCases)
    func prints(print: PosterPrint, variant: Variant) {
        let shade = { (role: KeyPath<Palette, Swatch>) in print.palette[keyPath: role].shade(variant.scheme, variant.contrast) }
        let ground = shade(\.ground)
        #expect(Contrast.ratio(shade(\.ink), on: ground, over: ground) >= 4.5, "\(print.name)")
        #expect(Contrast.ratio(shade(\.ink), on: shade(\.card), over: ground) >= 4.5, "\(print.name), on a card")
        #expect(Contrast.ratio(shade(\.onDeep), on: shade(\.deep), over: ground) >= 4.5, "\(print.name), on the main button")
    }

    @Test("fills the line with every word, however high", arguments: Phase.allCases, [12.0, 60, 150, 300, 700])
    func words(phase: Phase, height: Double) {
        let box = CGRect(x: 16, y: 100, width: 408, height: height)
        for language in [Language.turkish, .english] {
            let bounds = Language.$rehearsed.withValue(language) { PosterWord.of(phase) }.outline(in: box).boundingRect
            #expect(abs(bounds.minX - box.minX) < 0.5 && abs(bounds.maxX - box.maxX) < 0.5, "\(bounds)")
            #expect(abs(bounds.minY - box.minY) < 0.5 && abs(bounds.maxY - box.maxY) < 0.5, "\(bounds)")
        }
    }

    @Test("says something else in English", arguments: Phase.allCases)
    func english(phase: Phase) {
        let word = Language.$rehearsed.withValue(.english) { PosterWord.of(phase) }
        #expect(word != PosterWord.of(phase) && !word.letters.contains(.dottedI) && !word.letters.contains(.dottedO))
    }

    @Test("goes down one line with every step of the work")
    func lines() {
        let steps = (0..<9).map { PosterBoard.line(at: 0.92 * pow(0.68, Double($0))) }
        #expect(steps == [0, 1, 2, 3, 4, 5, 6, 6, 6])
    }
}
