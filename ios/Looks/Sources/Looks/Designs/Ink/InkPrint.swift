import Accelerate
import SwiftUI

/// The two tones ink has on paper, each as red, green and blue: dense, and thinned with water.
struct InkTones: Equatable {
    let dense: [Double]
    let pale: [Double]

    init(dense: [Double], pale: [Double]) {
        self.dense = dense
        self.pale = pale
    }

    init(_ colors: Colors) {
        let shade = { (role: KeyPath<Palette, Swatch>) in colors.palette[keyPath: role].shade(colors.scheme, colors.contrast).parts }
        dense = shade(\.ink)
        pale = shade(\.signalText)
    }
}

/// Pigment on a wash. The numbers say how much of the paper each covers, 0...1.
struct InkPrint {
    let pigment: InkPlane
    let wash: InkPlane

    /// A picture that is clear wherever there is no ink.
    func picture(in tones: InkTones) -> CGImage? {
        let side = pigment.side, count = vDSP_Length(side * side)
        let below = wash - wash * pigment
        let colors = zip(tones.dense, tones.pale).map { dense, pale in Float(255 * pale) * below + Float(255 * dense) * pigment }
        var bytes = [UInt8](repeating: 0, count: side * side * 4)
        bytes.withUnsafeMutableBufferPointer { bytes in
            guard let first = bytes.baseAddress else { return }
            for (channel, plane) in (colors + [255 * (below + pigment)]).enumerated() { vDSP_vfixru8(plane.values, 1, first + channel, 4, count) }
        }
        guard let provider = CGDataProvider(data: Data(bytes) as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        return CGImage(
            width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: side * 4, space: space,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }
}
