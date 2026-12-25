import Accelerate

/// Numbers without a pattern, 0...1, that are the same every time and on every device.
struct InkDice {
    private var state: UInt64

    init(seed: UInt64) { state = seed &* 0x9E37_79B9_7F4A_7C15 }

    mutating func roll() -> Float {
        state ^= state << 13
        state ^= state >> 7
        state ^= state << 17
        return Float(state >> 40) / 16_777_216
    }

    mutating func rolls(_ count: Int) -> [Float] { (0..<count).map { _ in roll() } }
}

extension InkPlane {
    /// Soft hills and valleys, 0...1, so many of them next to each other.
    static func hills(side: Int, count: Int, seed: UInt64) -> InkPlane {
        var dice = InkDice(seed: seed)
        return InkPlane(side: side, stretched(dice.rolls(count * count), (count, count), to: (side, side)))
    }

    /// Every point for itself, like the grain of paper.
    static func grain(side: Int) -> InkPlane {
        // a loop of our own would be too slow for so many; that the numbers may differ a little by device is not seen in grain
        let ramp = vDSP.ramp(withInitialValue: Float(0.5), increment: 0.754_877_7, count: side * side)
        return InkPlane(side: side, vDSP.multiply(43_758.547, vForce.sin(ramp))).fraction
    }

    /// Makes a small table of numbers large, with smooth ways between them.
    static func stretched(_ numbers: [Float], _ size: (width: Int, height: Int), to large: (width: Int, height: Int)) -> [Float] {
        var numbers = numbers
        var result = [Float](repeating: 0, count: large.width * large.height)
        numbers.withUnsafeMutableBytes { small in
            result.withUnsafeMutableBytes { result in
                var source = vImage_Buffer(data: small.baseAddress, height: vImagePixelCount(size.height), width: vImagePixelCount(size.width), rowBytes: size.width * 4)
                var target = vImage_Buffer(data: result.baseAddress, height: vImagePixelCount(large.height), width: vImagePixelCount(large.width), rowBytes: large.width * 4)
                vImageScale_PlanarF(&source, &target, nil, vImage_Flags(kvImageEdgeExtend))
            }
        }
        return result
    }

    func enlarged(to side: Int) -> InkPlane { InkPlane(side: side, Self.stretched(values, (self.side, self.side), to: (side, side))) }
}
