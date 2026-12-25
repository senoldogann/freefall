import Accelerate

/// A square of numbers, one for each point of a picture, worked on as a whole.
///
/// The owner's phone runs a debug build. A loop of our own over half a million points takes seconds there, one of Accelerate
/// less than a millisecond, so no loop here ever visits single points.
struct InkPlane: Sendable {
    let side: Int
    let values: [Float]

    init(side: Int, _ values: [Float]) {
        self.side = side
        self.values = values
    }

    /// The same number everywhere.
    init(side: Int, all number: Float) { self.init(side: side, [Float](repeating: number, count: side * side)) }

    static func + (one: InkPlane, other: InkPlane) -> InkPlane { InkPlane(side: one.side, vDSP.add(one.values, other.values)) }
    static func - (one: InkPlane, other: InkPlane) -> InkPlane { InkPlane(side: one.side, vDSP.subtract(one.values, other.values)) }
    static func * (one: InkPlane, other: InkPlane) -> InkPlane { InkPlane(side: one.side, vDSP.multiply(one.values, other.values)) }
    static func / (one: InkPlane, other: InkPlane) -> InkPlane { InkPlane(side: one.side, vDSP.divide(one.values, other.values)) }
    static func + (number: Float, plane: InkPlane) -> InkPlane { InkPlane(side: plane.side, vDSP.add(number, plane.values)) }
    static func * (number: Float, plane: InkPlane) -> InkPlane { InkPlane(side: plane.side, vDSP.multiply(number, plane.values)) }

    var squared: InkPlane { InkPlane(side: side, vDSP.square(values)) }
    var magnitude: InkPlane { InkPlane(side: side, vDSP.absolute(values)) }
    var reciprocal: InkPlane { InkPlane(side: side, vForce.reciprocal(values)) }
    /// What is left behind the comma, 0..<1.
    var fraction: InkPlane { InkPlane(side: side, vDSP.subtract(values, vForce.floor(values))) }

    func clipped(to range: ClosedRange<Float>) -> InkPlane { InkPlane(side: side, vDSP.clip(values, to: range)) }
    /// The larger of two numbers at each point: where either ink lies, there is ink.
    func or(_ other: InkPlane) -> InkPlane { InkPlane(side: side, vDSP.maximum(values, other.values)) }

    func through(_ curve: InkCurve) -> InkPlane { through(curve, times: 1, plus: 0) }

    /// Sends every number through a curve, after it was multiplied and moved.
    func through(_ curve: InkCurve, times factor: Float, plus offset: Float) -> InkPlane {
        var (scale, start) = (curve.scale * factor, curve.scale * offset + curve.offset)
        let result = [Float](unsafeUninitializedCapacity: values.count) { result, count in
            guard let first = result.baseAddress else { return }
            vDSP_vtabi(values, 1, &scale, &start, curve.table, vDSP_Length(curve.table.count), first, 1, vDSP_Length(values.count))
            count = values.count
        }
        return InkPlane(side: side, result)
    }

    /// Rows become columns.
    var turned: InkPlane {
        var result = [Float](repeating: 0, count: values.count)
        vDSP_mtrans(values, 1, &result, 1, vDSP_Length(side), vDSP_Length(side))
        return InkPlane(side: side, result)
    }
}

/// A curve as a table, so that a whole plane can go through it at once. Beyond its ends it goes on level.
struct InkCurve: Sendable {
    let table: [Float]
    let scale: Float
    let offset: Float

    init(over range: ClosedRange<Float>, _ height: (Float) -> Float) {
        let steps = 256, step = (range.upperBound - range.lowerBound) / Float(steps)
        table = (0...steps).map { height(range.lowerBound + Float($0) * step) }
        scale = 1 / step
        offset = -range.lowerBound / step
    }

    /// From 0 to 1 between two places, without a corner at either.
    static func rise(_ from: Float, _ to: Float, _ place: Float) -> Float {
        let part = min(max((place - from) / (to - from), 0), 1)
        return part * part * (3 - 2 * part)
    }
}
