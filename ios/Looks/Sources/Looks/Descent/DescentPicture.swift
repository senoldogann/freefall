import SwiftUI

/// A request as a fall from the night sky to the ground. Each moment stands where it happened, a thought is a thicker stroke, and where he was asked a
/// parachute opens. It looks the same in every look, because it is shown to others. 440 x 956 points.
public struct DescentPicture: View {
    private let descent: Descent
    private let plan: DescentPlan
    @Environment(\.lettering) private var lettering

    public init(_ descent: Descent) {
        self.descent = descent
        plan = DescentPlan(descent)
    }

    public var body: some View {
        ZStack(alignment: .topLeading) {
            LinearGradient(stops: Self.sky, startPoint: .top, endPoint: .bottom)
            Canvas { context, _ in draw(in: &context) }
            Text(verbatim: "Freefall").font(face(.bold, 13)).tracking(0.3).foregroundStyle(.white.opacity(0.7)).offset(x: 28, y: 29)
            Text(descent.said)
                .font(face(.semibold, 21)).tracking(-0.2).lineSpacing(3)
                .lineLimit(4).minimumScaleFactor(0.8)
                .frame(width: 384, height: 122, alignment: .topLeading)
                .offset(x: 28, y: 66)
            ForEach(Array(zip(descent.moments, plan.labels).enumerated()), id: \.offset) { at, one in words(of: one.0, at: one.1, isTimed: plan.timed.contains(at)) }
            HStack(spacing: 0) {
                let sums = descent.sums(in: .now)
                ForEach(Array(sums.enumerated()), id: \.offset) { at, sum in
                    if at > 0 { Spacer(minLength: 8) }
                    Text(sum)
                }
            }
            .font(face(.semibold, 14))
            .frame(width: 384)
            .offset(x: 28, y: 908)
        }
        .foregroundStyle(.white)
        .frame(width: DescentPlan.size.width, height: DescentPlan.size.height, alignment: .topLeading)
        .clipped()
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(descent.said)
        .accessibilityValue(descent.moments.map { "\(Descent.seconds($0.at, in: .now)): \([$0.what, $0.more].filter { !$0.isEmpty }.joined(separator: ", "))" }.joined(separator: ". "))
    }

    // MARK: words

    private func words(of moment: Descent.Moment, at height: Double, isTimed: Bool) -> some View {
        let isLoud = moment.kind.isLoud
        return VStack(alignment: .leading, spacing: 2) {
            Text(moment.what).font(face(isLoud ? .heavy : .semibold, isLoud ? 17 : 15)).foregroundStyle(.white.opacity(isLoud ? 1 : 0.86))
            if !moment.more.isEmpty { Text(moment.more).font(face(.regular, 12.5)).foregroundStyle(.white.opacity(0.66)) }
        }
        .lineLimit(1)
        .minimumScaleFactor(0.75)
        .frame(width: DescentPlan.wordsWidth, alignment: .leading)
        .offset(x: DescentPlan.words, y: height - (isLoud ? 11 : 10))
        .overlay(alignment: .topLeading) {
            if isTimed {
                Text(Descent.seconds(moment.at, in: .now)).font(face(.semibold, 12, .cockpit)).foregroundStyle(.white.opacity(0.6))
                    .frame(width: 60, alignment: .trailing)
                    .offset(x: -20, y: plan.point(at: moment.at).y - 8)
            }
        }
    }

    /// These letters belong to the drawing, so they do not grow with the text of the phone.
    private func face(_ weight: Font.Weight, _ points: CGFloat, _ family: Family = .grotesk) -> Font {
        Lettering(type: lettering.type, family: family, isBold: false, size: .large).font(Cut(family, .body, weight), points: points)
    }

    // MARK: the fall

    private static let sky: [Gradient.Stop] = [
        .init(color: Color(red: 0.016, green: 0.027, blue: 0.035), location: 0), .init(color: Color(red: 0.031, green: 0.090, blue: 0.114), location: 0.30),
        .init(color: Color(red: 0.078, green: 0.259, blue: 0.302), location: 0.62), .init(color: Color(red: 0.302, green: 0.290, blue: 0.271), location: 0.80),
        .init(color: Color(red: 0.886, green: 0.349, blue: 0.110), location: 0.97), .init(color: Color(red: 1, green: 0.478, blue: 0.212), location: 1),
    ]
    private static let thought = Color(red: 0.498, green: 0.890, blue: 0.902)
    private static let silk = Color(red: 1, green: 0.416, blue: 0.169)
    private static let light = Color(red: 1, green: 0.690, blue: 0.541)
    private static let line = Color(red: 1, green: 0.851, blue: 0.780)
    private static let earth = Color(red: 0.165, green: 0.059, blue: 0.024)
    private static let ember = Color(red: 0.851, green: 0.282, blue: 0.059)

    private func draw(in context: inout GraphicsContext) {
        for star in Self.stars { context.fill(Path(ellipseIn: star.0), with: .color(.white.opacity(star.1))) }
        context.fill(Self.hills, with: .color(Self.earth.opacity(0.55)))
        for moment in zip(descent.moments, plan.labels) { context.stroke(lead(from: moment.0, to: moment.1), with: .color(.white.opacity(0.28)), lineWidth: 1) }
        let end = descent.total
        for thought in descent.thoughts where thought.lowerBound < end {
            context.stroke(fall(thought.lowerBound, min(thought.upperBound, end)), with: .color(Self.thought.opacity(0.55)), style: StrokeStyle(lineWidth: 5, lineCap: .round, lineJoin: .round))
        }
        context.stroke(fall(0, end), with: .color(.white.opacity(0.9)), style: StrokeStyle(lineWidth: 2, lineJoin: .round))
        for moment in descent.moments { mark(moment, in: &context) }
    }

    private func fall(_ from: Double, _ to: Double) -> Path {
        let count = max(Int((to - from) / max(descent.total, 0.1) * 260), 2)
        return Path { path in path.addLines((0...count).map { plan.point(at: from + (to - from) * Double($0) / Double(count)) }) }
    }

    /// From where it happened to its words.
    private func lead(from moment: Descent.Moment, to height: Double) -> Path {
        let point = plan.point(at: moment.at)
        return Path { path in path.addLines([CGPoint(x: point.x + 14, y: point.y), CGPoint(x: 206, y: height), CGPoint(x: 214, y: height)]) }
    }

    private func mark(_ moment: Descent.Moment, in context: inout GraphicsContext) {
        let point = plan.point(at: moment.at)
        let dot = { (radius: Double) in Path(ellipseIn: CGRect(x: point.x - radius, y: point.y - radius, width: 2 * radius, height: 2 * radius)) }
        switch moment.kind {
        case .said: context.fill(dot(6), with: .color(.white))
        case .step, .yes, .no: context.fill(dot(4), with: .color(.white))
        case .asked:
            var above = context
            above.translateBy(x: point.x, y: point.y)
            above.fill(Self.canopy, with: .color(Self.silk))
            above.fill(Self.gore, with: .color(Self.light.opacity(0.75)))
            above.stroke(Self.cords, with: .color(Self.line), lineWidth: 1.1)
            context.fill(dot(6), with: .color(.white))
        case .landed, .failed:
            context.fill(dot(11), with: .color(.white))
            let sign = Path { path in
                if moment.kind == .landed {
                    path.addLines([CGPoint(x: point.x - 5, y: point.y), CGPoint(x: point.x - 1.4, y: point.y + 4), CGPoint(x: point.x + 5.2, y: point.y - 4)])
                } else {
                    path.addLines([CGPoint(x: point.x - 4, y: point.y - 4), CGPoint(x: point.x + 4, y: point.y + 4)])
                    path.addLines([CGPoint(x: point.x + 4, y: point.y - 4), CGPoint(x: point.x - 4, y: point.y + 4)])
                }
            }
            context.stroke(sign, with: .color(Self.ember), style: StrokeStyle(lineWidth: 2.6, lineCap: .round, lineJoin: .round))
        }
    }

    /// The parachute over a point at zero.
    private static let canopy = Path { path in
        path.move(to: CGPoint(x: -33, y: -36))
        path.addCurve(to: CGPoint(x: 0, y: -67), control1: CGPoint(x: -33, y: -53), control2: CGPoint(x: -18, y: -67))
        path.addCurve(to: CGPoint(x: 33, y: -36), control1: CGPoint(x: 18, y: -67), control2: CGPoint(x: 33, y: -53))
        for x in [11.0, -11, -33] { path.addQuadCurve(to: CGPoint(x: x, y: -36), control: CGPoint(x: x + 11, y: -43)) }
        path.closeSubpath()
    }
    private static let gore = Path { path in
        path.move(to: CGPoint(x: -11, y: -36))
        path.addQuadCurve(to: CGPoint(x: 0, y: -67), control: CGPoint(x: -9, y: -62))
        path.addQuadCurve(to: CGPoint(x: 11, y: -36), control: CGPoint(x: 9, y: -62))
        path.addQuadCurve(to: CGPoint(x: -11, y: -36), control: CGPoint(x: 0, y: -43))
        path.closeSubpath()
    }
    private static let cords = Path { path in
        for x in [-33.0, -11, 11, 33] { path.addLines([CGPoint(x: x, y: -36), .zero]) }
    }

    private static let hills = Path { path in
        let ground = DescentPlan.ground, size = DescentPlan.size
        path.move(to: CGPoint(x: 0, y: ground + 9))
        path.addQuadCurve(to: CGPoint(x: 220, y: ground + 8), control: CGPoint(x: 110, y: ground + 1))
        path.addQuadCurve(to: CGPoint(x: 440, y: ground + 5), control: CGPoint(x: 330, y: ground + 15))
        path.addLines([CGPoint(x: size.width, y: ground + 5), CGPoint(x: size.width, y: size.height), CGPoint(x: 0, y: size.height), CGPoint(x: 0, y: ground + 9)])
    }

    /// Always the same ones, fewer and fainter the further down.
    private static let stars: [(CGRect, Double)] = (0..<70).map { number in
        let part = { (seed: Double, factor: Double) in let value = sin(Double(number) * seed) * factor; return value - value.rounded(.down) }
        let x = part(91.7, 43758.5), y = part(47.3, 12543.1), radius = 0.4 + 0.08 * Double(number * 7 % 10)
        return (CGRect(x: x * DescentPlan.size.width - radius, y: y * 430 - radius, width: 2 * radius, height: 2 * radius), 0.15 + 0.5 * (1 - y))
    }
}
