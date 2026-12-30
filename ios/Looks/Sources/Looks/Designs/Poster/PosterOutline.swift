import SwiftUI

/// Draws one letter into a box, from the measures that all letters share.
struct PosterOutline {
    private let w: CGFloat
    private let h: CGFloat
    private let unit: CGFloat
    /// The weight of upright and of level strokes.
    private let t: CGFloat
    private let b: CGFloat
    private let gap: CGFloat
    private let dot: CGFloat
    /// The outer shoulders of a round letter, and those of the space inside.
    private let outer: CGSize
    private let inner: CGSize

    init(width: CGFloat, height: CGFloat, weight: PosterLetter.Weight) {
        w = width
        h = height
        unit = weight.unit
        t = weight.stem
        b = weight.bar
        gap = weight.gap
        dot = weight.dot
        outer = CGSize(width: width / 2, height: unit * 0.52)
        inner = CGSize(width: (width - 2 * t) / 2, height: unit * 0.17)
    }

    func drawn(_ letter: PosterLetter) -> Path {
        var pen = PosterPen()
        switch letter {
        case .a: a(&pen)
        case .d: d(&pen)
        case .e: e(&pen)
        case .i: pen.block(0, 0, w, h)
        case .dottedI:
            // the higher the letter is stretched, the further its dot flies off
            let hop = gap + max(h - unit * 4, 0) * 0.035
            pen.block(0, 0, w, dot)
            pen.block(0, dot + hop, w, h - dot - hop)
        case .l: l(&pen)
        case .m: m(&pen)
        case .n: n(&pen)
        case .o: o(&pen, from: 0)
        case .dottedO:
            let width = (w - gap * 1.6) / 2 * 0.84, side = (w - gap * 1.6) / 2 * 0.16
            pen.block(side, 0, width, dot)
            pen.block(w - side - width, 0, width, dot)
            o(&pen, from: dot + gap)
        case .p: p(&pen)
        case .r: r(&pen)
        case .s: s(&pen)
        case .t:
            pen.block(0, 0, w, b)
            pen.block((w - t) / 2, b, t, h - b)
        case .u: u(&pen)
        case .y: y(&pen)
        case .question: question(&pen)
        case .space: break
        }
        return pen.path
    }

    private func a(_ pen: inout PosterPen) {
        let top = t * 1.3, side = (w - top) / 2, bar = min(h * 0.74, h - w * 0.56), low = bar + b * 0.86
        // the inner edges run along the outer ones and meet in the middle
        func edge(_ y: CGFloat) -> CGFloat { side - side * y / h + t }
        pen.move(side, 0)
        pen.line((side + top, 0), (w, h), (w - t, h), (w - edge(low), low), (edge(low), low), (t, h), (0, h))
        pen.close()
        pen.move(w / 2, h * (side + t - w / 2) / side)
        pen.line((edge(bar), bar), (w - edge(bar), bar))
        pen.close()
    }

    private func d(_ pen: inout PosterPen) {
        let flat = w * 0.44
        pen.move(0, 0)
        pen.line((flat, 0))
        pen.rise(w, outer.height)
        pen.line((w, h - outer.height))
        pen.lean(flat, h)
        pen.line((0, h))
        pen.close()
        bowl(&pen, from: b, to: h - b)
    }

    private func e(_ pen: inout PosterPen) {
        let middle = h * 0.485, arm = w * 0.93
        pen.move(0, 0)
        pen.line((w, 0), (w, b), (t, b), (t, middle - b / 2), (arm, middle - b / 2), (arm, middle + b / 2), (t, middle + b / 2), (t, h - b), (w, h - b), (w, h), (0, h))
        pen.close()
    }

    private func l(_ pen: inout PosterPen) {
        pen.move(0, 0)
        pen.line((t, 0), (t, h - b), (w, h - b), (w, h), (0, h))
        pen.close()
    }

    private func m(_ pen: inout PosterPen) {
        let post = t * 0.94, head = t * 1.12, foot = t * 0.26, top = h * 0.24
        pen.move(0, 0)
        pen.line((head, 0), (w / 2, h * 0.62), (w - head, 0), (w, 0), (w, h), (w - post, h), (w - post, top))
        pen.line((w / 2 + foot, h), (w / 2 - foot, h), (post, top), (post, h), (0, h))
        pen.close()
    }

    private func n(_ pen: inout PosterPen) {
        let post = t * 0.94, head = t * 1.12, deep = h * 0.66
        pen.move(0, 0)
        pen.line((head, 0), (w - post, deep), (w - post, 0), (w, 0), (w, h), (w - head, h), (post, h - deep), (post, h), (0, h))
        pen.close()
    }

    private func o(_ pen: inout PosterPen, from top: CGFloat) {
        pen.move(0, top + outer.height)
        pen.lean(w / 2, top)
        pen.rise(w, top + outer.height)
        pen.line((w, h - outer.height))
        pen.lean(w / 2, h)
        pen.rise(0, h - outer.height)
        pen.close()
        pen.move(t, top + b + inner.height)
        pen.line((t, h - b - inner.height))
        pen.lean(w / 2, h - b)
        pen.rise(w - t, h - b - inner.height)
        pen.line((w - t, top + b + inner.height))
        pen.lean(w / 2, top + b)
        pen.rise(t, top + b + inner.height)
        pen.close()
    }

    private func p(_ pen: inout PosterPen) {
        let low = h * 0.6, flat = w * 0.44
        pen.move(0, 0)
        pen.line((flat, 0))
        pen.rise(w, outer.height)
        pen.line((w, low - outer.height))
        pen.lean(flat, low)
        pen.line((t, low), (t, h), (0, h))
        pen.close()
        bowl(&pen, from: b, to: low - b)
    }

    private func r(_ pen: inout PosterPen) {
        let low = h * 0.56, waist = low - b / 2, flat = w * 0.44, round = min(w * 0.36, waist - outer.height)
        pen.move(0, 0)
        pen.line((flat, 0))
        pen.rise(w, outer.height)
        pen.line((w, waist - round))
        pen.lean(w * 0.82, waist)
        pen.rise(w, waist + w * 0.3)
        pen.line((w, h), (w - t, h), (w - t, low + inner.height))
        pen.lean(w - t - inner.width * 1.15, low)
        pen.line((t, low), (t, h), (0, h))
        pen.close()
        bowl(&pen, from: b, to: low - b)
    }

    private func s(_ pen: inout PosterPen) {
        let middle = h / 2, reach = w * 0.36, lift = b * 0.56
        // the upper edge of the spine leaves the inner side higher than the lower one leaves the outer side
        let high = middle - reach - lift, low = middle - reach * 1.3 + lift, end = max(middle - reach - lift - b * 1.9, outer.height)
        pen.move(w, end)
        pen.line((w, outer.height))
        pen.lean(w / 2, 0)
        pen.rise(0, outer.height)
        pen.line((0, low))
        pen.swing(w - t, h - high)
        pen.line((w - t, h - b - inner.height))
        pen.lean(w / 2, h - b)
        pen.rise(t, h - b - inner.height)
        pen.line((t, h - end), (0, h - end), (0, h - outer.height))
        pen.lean(w / 2, h)
        pen.rise(w, h - outer.height)
        pen.line((w, h - low))
        pen.swing(t, high)
        pen.line((t, b + inner.height))
        pen.lean(w / 2, b)
        pen.rise(w - t, b + inner.height)
        pen.line((w - t, end))
        pen.close()
    }

    private func u(_ pen: inout PosterPen) {
        pen.move(0, 0)
        pen.line((t, 0), (t, h - b - inner.height))
        pen.lean(w / 2, h - b)
        pen.rise(w - t, h - b - inner.height)
        pen.line((w - t, 0), (w, 0), (w, h - outer.height))
        pen.lean(w / 2, h)
        pen.rise(0, h - outer.height)
        pen.close()
    }

    private func y(_ pen: inout PosterPen) {
        let join = h * 0.56, arm = t * 1.06, left = (w - t) / 2
        pen.move(0, 0)
        pen.line((arm, 0), (w / 2, join * 0.66), (w - arm, 0), (w, 0), (w - left, join), (w - left, h), (left, h), (left, join))
        pen.close()
    }

    private func question(_ pen: inout PosterPen) {
        let left = (w - t) / 2, bend = h * 0.5, reach = w * 0.34, neck = h - dot - gap * 1.2, end = max(h * 0.33, outer.height)
        pen.move(0, end)
        pen.line((0, outer.height))
        pen.lean(w / 2, 0)
        pen.rise(w, outer.height)
        pen.line((w, bend - reach * 0.4))
        pen.swing(left + t, bend + reach)
        pen.line((left + t, neck), (left, neck), (left, bend + reach * 0.5))
        pen.swing(w - t, bend - reach * 0.9)
        pen.line((w - t, b + inner.height))
        pen.lean(w / 2, b)
        pen.rise(t, b + inner.height)
        pen.line((t, end))
        pen.close()
        pen.block(left, h - dot, t, dot)
    }

    /// The space inside D, P and R.
    private func bowl(_ pen: inout PosterPen, from top: CGFloat, to bottom: CGFloat) {
        let flat = w - t - inner.width * 1.15
        pen.move(t, top)
        pen.line((t, bottom), (flat, bottom))
        pen.rise(w - t, bottom - inner.height)
        pen.line((w - t, top + inner.height))
        pen.lean(flat, top)
        pen.close()
    }
}
