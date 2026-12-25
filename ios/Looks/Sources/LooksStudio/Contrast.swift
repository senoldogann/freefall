import Foundation
import Looks

/// How well one colour can be read on another, from 1 to 21, as the Web Content Accessibility Guidelines measure it.
public enum Contrast {
    /// Both may be transparent: `ground` lies on `below`.
    public static func ratio(_ text: Shade, on ground: Shade, over below: Shade) -> Double {
        let ground = blend(ground, over: below.parts)
        return ratio(blend(text, over: ground), ground)
    }

    public static func ratio(_ text: Shade, on pixel: [Double]) -> Double { ratio(blend(text, over: pixel), pixel) }

    private static func ratio(_ one: [Double], _ other: [Double]) -> Double {
        let (one, other) = (luminance(one), luminance(other))
        return (max(one, other) + 0.05) / (min(one, other) + 0.05)
    }

    private static func blend(_ shade: Shade, over ground: [Double]) -> [Double] {
        zip(shade.parts, ground).map { $0 * shade.opacity + $1 * (1 - shade.opacity) }
    }

    private static func luminance(_ parts: [Double]) -> Double {
        let light = parts.map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
        return 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
    }
}
