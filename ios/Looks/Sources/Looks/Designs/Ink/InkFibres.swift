import Accelerate
import CoreGraphics

extension InkPlane {
    /// Fibres that lie in the paper in every direction. The brighter, the faster ink runs along them.
    static func fibres(side: Int, count: Int, length: ClosedRange<CGFloat>, width: CGFloat, seed: UInt64) -> InkPlane {
        var dice = InkDice(seed: seed)
        return drawn(side: side) { context in
            context.setLineWidth(width)
            for fibre in 0..<count {
                let long = length.lowerBound + CGFloat(dice.roll()) * (length.upperBound - length.lowerBound)
                let start = CGPoint(x: CGFloat(dice.roll()) * CGFloat(side), y: CGFloat(dice.roll()) * CGFloat(side))
                let angle = CGFloat(dice.roll()) * 2 * .pi, bow = angle + (CGFloat(dice.roll()) - 0.5) * 1.1
                // the brightest last, so that they stay on top
                context.setStrokeColor(gray: 0.35 + 0.65 * CGFloat(fibre) / CGFloat(count), alpha: 1)
                context.move(to: start)
                context.addQuadCurve(to: start.moved(long, angle), control: start.moved(long / 2, bow))
                context.strokePath()
            }
        }
    }

    /// Fine channels that lead away from the drop, wide at its edge and thinner on the way. Most are short, a few are long.
    static func channels(side: Int, count: Int, from radius: Float, length: ClosedRange<CGFloat>, width: CGFloat, seed: UInt64) -> InkPlane {
        var dice = InkDice(seed: seed)
        let middle = CGPoint(x: CGFloat(side) / 2, y: CGFloat(side) / 2), steps = 9
        return drawn(side: side) { context in
            context.setLineCap(.round)
            context.setBlendMode(.lighten)
            for channel in 0..<count {
                let outwards = (CGFloat(channel) + 0.9 * CGFloat(dice.roll())) / CGFloat(count) * 2 * .pi
                let long = length.lowerBound + pow(CGFloat(dice.roll()), 2.4) * (length.upperBound - length.lowerBound)
                let strength = 0.6 + 0.4 * CGFloat(dice.roll())
                var place = middle.moved(CGFloat(radius) * CGFloat(side) / 2 * 0.95, outwards)
                var heading = outwards + (CGFloat(dice.roll()) - 0.5) * 0.9, bend: CGFloat = 0
                for step in 0..<steps {
                    let rest = 1 - CGFloat(step) / CGFloat(steps)
                    bend = bend * 0.7 + (CGFloat(dice.roll()) - 0.5) * 0.75
                    heading += bend + (outwards - heading) * 0.12
                    let next = place.moved(long / CGFloat(steps), heading)
                    context.setLineWidth(width * (0.35 + 0.65 * rest))
                    context.setStrokeColor(gray: strength * (0.3 + 0.7 * rest), alpha: 1)
                    context.move(to: place)
                    context.addLine(to: next)
                    context.strokePath()
                    place = next
                }
            }
        }
    }

    private static func drawn(side: Int, _ draw: (CGContext) -> Void) -> InkPlane {
        var bytes = [UInt8](repeating: 0, count: side * side)
        bytes.withUnsafeMutableBytes { bytes in
            guard let context = CGContext(data: bytes.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return }
            draw(context)
        }
        return 1 / 255 * InkPlane(side: side, vDSP.integerToFloatingPoint(bytes, floatingPointType: Float.self))
    }
}

private extension CGPoint {
    func moved(_ distance: CGFloat, _ angle: CGFloat) -> CGPoint { CGPoint(x: x + cos(angle) * distance, y: y + sin(angle) * distance) }
}
