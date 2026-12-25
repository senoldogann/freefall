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
    func or(_ other: InkPlane) -> InkPlane { InkPlane(side: side, vDSP.maximum(values, other.values)) }

    /// Sends every number through a curve.
    func through(_ curve: InkCurve) -> InkPlane {
        var (scale, offset) = (curve.scale, curve.offset)
        var result = [Float](repeating: 0, count: values.count)
        vDSP_vtabi(values, 1, &scale, &offset, curve.table, vDSP_Length(curve.table.count), &result, 1, vDSP_Length(values.count))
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
        let steps = 512, step = (range.upperBound - range.lowerBound) / Float(steps)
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
