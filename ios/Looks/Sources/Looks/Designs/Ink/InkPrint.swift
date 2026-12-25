import Accelerate
import SwiftUI

extension InkPlane {
    /// A picture in one colour: clear where a number is 0, covered where it is 1.
    func picture(in shade: Shade) -> CGImage? {
        // one colour has only 256 strengths, which a table turns into pixels faster than any arithmetic
        let strengths = (0...255).map { level in
            let parts = shade.parts.map { UInt32(($0 * Double(level)).rounded()) }
            return Float(bitPattern: parts[0] | parts[1] << 8 | parts[2] << 16 | UInt32(level) << 24)
        }
        var levels = [UInt8](repeating: 0, count: values.count)
        var pixels = Data(count: values.count * 4)
        values.withUnsafeBytes { values in
            levels.withUnsafeMutableBytes { levels in
                pixels.withUnsafeMutableBytes { pixels in
                    // the call only reads this one, though its type does not say so
                    var source = buffer(UnsafeMutableRawPointer(mutating: values.baseAddress), 4)
                    var middle = buffer(levels.baseAddress, 1), target = buffer(pixels.baseAddress, 4)
                    vImageConvert_PlanarFtoPlanar8(&source, &middle, 1, 0, vImage_Flags(kvImageNoFlags))
                    vImageLookupTable_Planar8toPlanarF(&middle, &target, strengths, vImage_Flags(kvImageNoFlags))
                }
            }
        }
        guard let provider = CGDataProvider(data: pixels as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        return CGImage(
            width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: side * 4, space: space,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }

    private func buffer(_ data: UnsafeMutableRawPointer?, _ bytes: Int) -> vImage_Buffer {
        vImage_Buffer(data: data, height: vImagePixelCount(side), width: vImagePixelCount(side), rowBytes: side * bytes)
    }
}

/// Ink on paper: thinned with water, and over it the pigment.
struct InkLayers {
    let wash: InkPlane
    let pigment: InkPlane
}

struct InkPrint: View {
    /// Made here and not handed over: SwiftUI compares what a view is given with what it had before, and to go through half a million
    /// numbers one by one takes longer than to draw them.
    let layers: () -> InkLayers
    @Environment(\.colors) private var colors

    var body: some View {
        let layers = layers()
        ZStack {
            // washed ink has the colour that the look has for text of this kind
            InkSheet(picture: layers.wash.picture(in: shade(\.signalText)))
            InkSheet(picture: layers.pigment.picture(in: shade(\.ink)))
        }
    }

    private func shade(_ role: KeyPath<Palette, Swatch>) -> Shade { colors.palette[keyPath: role].shade(colors.scheme, colors.contrast) }
}

/// A plane in one colour, as large as its place.
struct InkSheet: View {
    let picture: CGImage?

    var body: some View {
        if let picture {
            Image(decorative: picture, scale: 1).resizable().interpolation(.high)
                // the numbers behind it move, never the picture. SwiftUI would fade every picture into the next for as long as a number
                // is on its way, and with thirty of them a second they lie on top of each other
                .contentTransition(.identity)
                .aspectRatio(1, contentMode: .fit)
        }
    }
}
