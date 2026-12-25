import SwiftUI

/// The arc that goes round the dial while something is being done. On the phone iOS turns it by itself, so the app has nothing to
/// draw however long the work takes. Pictures, Reduce Motion and the Mac show it where it is at `flight.time`.
struct AltimeterArc: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    @Environment(\.frozenTime) private var frozenTime

    /// In seconds, and how much of the circle it covers.
    fileprivate static let round = 1.6
    fileprivate static let length = 0.28

    var body: some View {
        #if os(iOS)
        if frozenTime == nil, !flight.isStill { TurningArc(colour: colors.signal).allowsHitTesting(false) } else { arc }
        #else
        arc
        #endif
    }

    private var arc: some View {
        Circle()
            .inset(by: 2)
            .trim(from: 0, to: Self.length)
            .stroke(AngularGradient(colors: [colors.signal.opacity(0), colors.signal], center: .center, startAngle: .zero, endAngle: .degrees(101)), style: StrokeStyle(lineWidth: 4, lineCap: .round))
            .rotationEffect(.degrees(flight.time.truncatingRemainder(dividingBy: Self.round) / Self.round * 360 - 90))
    }
}

#if os(iOS)
/// The same arc as a layer, which is handed over once and turned by the render server.
private struct TurningArc: UIViewRepresentable {
    let colour: Color
    @Environment(\.self) private var environment

    func makeUIView(context: Context) -> ArcView { ArcView() }
    func updateUIView(_ view: ArcView, context: Context) { view.paint(colour.resolve(in: environment).cgColor) }
}

private final class ArcView: UIView {
    private let light = CAGradientLayer()
    private let arc = CAShapeLayer()

    init() {
        super.init(frame: .zero)
        light.type = .conic
        light.startPoint = CGPoint(x: 0.5, y: 0.5)
        light.endPoint = CGPoint(x: 1, y: 0.5)
        // clear again behind the arc, or its round end would be seen there as a dot
        light.locations = [0, NSNumber(value: AltimeterArc.length), 0.64, 0.64]
        arc.fillColor = nil
        arc.strokeColor = UIColor.black.cgColor
        arc.lineWidth = 4
        arc.lineCap = .round
        light.mask = arc
        layer.addSublayer(light)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not made from a file") }

    func paint(_ colour: CGColor) {
        let clear = colour.copy(alpha: 0) ?? colour
        light.colors = [clear, colour, colour, clear]
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        light.bounds = bounds
        light.position = CGPoint(x: bounds.midX, y: bounds.midY)
        arc.frame = light.bounds
        arc.path = UIBezierPath(arcCenter: light.position, radius: min(bounds.width, bounds.height) / 2 - 2, startAngle: 0, endAngle: AltimeterArc.length * 2 * .pi, clockwise: true).cgPath
        CATransaction.commit()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { turn() }
    }

    private func turn() {
        let turn = CABasicAnimation(keyPath: "transform.rotation.z")
        turn.fromValue = -Double.pi / 2
        turn.toValue = 1.5 * Double.pi
        turn.duration = AltimeterArc.round
        turn.repeatCount = .infinity
        // or iOS takes it away when the app leaves the screen, and the arc stands still when it comes back
        turn.isRemovedOnCompletion = false
        // as often as the needle is drawn; the render server would go as fast as the screen can
        turn.preferredFrameRateRange = CAFrameRateRange(minimum: 24, maximum: 30, preferred: 30)
        light.add(turn, forKey: "turn")
    }
}
#endif
