import SwiftUI

/// How a 2027 look puts the parts on the screen: every look has a plan of its own.
struct KitPlan {
    /// What stands below what. The bar and the notices come first, the controls last, and what iOS has to be asked for follows the words.
    enum Place { case stage, words, keys, ideas }

    let order: [Place]
    let alignment: TextAlignment
    /// How much of the screen the stage gets while there is little to read. It gives way to a long answer, and grows while the owner
    /// speaks.
    let share: Double
    let keys: KitKeys.Form?
    /// Nil for a look that shows its signs instead of sentences.
    let ideas: IdeaStyle?
    let margin: CGFloat
    /// How much of the drawing on the ground gives way under words: 0 where it is even anyway, 1 where nothing of it is left.
    let calm: Double
}

/// Puts the parts where the plan has them. Each look still owns its stage, backdrop and badge, and what goes out from the stage over the
/// whole screen, behind everything else.
struct KitHome<Ground: View>: View {
    let parts: HomeParts
    let plan: KitPlan
    /// Is told the flight as it is in this frame, and where the stage is on the screen.
    @ViewBuilder let ground: (Flight, CGRect) -> Ground
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.isBare) private var isBare
    @Environment(\.isEmblem) private var isEmblem

    var body: some View {
        if isEmblem { emblem } else { screen }
    }

    /// The stage and what goes out from it, and nothing else: what icon and island are made of.
    private var emblem: some View {
        GeometryReader { area in
            Running(flight: parts.flight, level: parts.level, rate: nil) { flight in ground(flight, CGRect(origin: .zero, size: area.size)) }
            parts.stage.frame(width: area.size.width, height: area.size.height)
        }
    }

    private var screen: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                KitColumn(room: area.size.height - foot, spacing: 14, stage: stageHeights(on: area.size.height)) {
                    bar.opacity(isBare ? 0 : 1)
                    parts.notices.opacity(isBare ? 0 : 1).multilineTextAlignment(plan.alignment).frame(maxWidth: .infinity, alignment: Alignment(horizontal: plan.alignment.asHorizontal, vertical: .top))
                    ForEach(order, id: \.self) { place in part(place) }
                }
                .padding(.horizontal, plan.margin)
                .padding(.bottom, foot)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls.opacity(isBare ? 0 : 1) }
        .backgroundPreferenceValue(PlacedParts.self) { placed in
            GeometryReader { area in
                if let stage = placed[.stage]?.first {
                    Running(flight: parts.flight, level: parts.level, rate: look.motion.stageRate.inPhase(parts.flight.phase)) { flight in ground(flight, area[stage]) }
                }
                if plan.calm > 0 {
                    ForEach([HomePart.words, .question, .steps, .ideas, .answerKeys], id: \.self) { part in
                        if let place = placed[part]?.first { Calm(strength: plan.calm, place: area[place]) }
                    }
                }
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }

    private var foot: CGFloat { 20 }

    /// The order of the plan. Where there is much to read, a stage at the foot would be pushed off the screen, so it comes earlier.
    private var order: [KitPlan.Place] {
        let usual = plan.order.filter { $0 != .ideas || parts.hasIdeas }, others = usual.filter { $0 != .stage }
        if textSize.isAccessibilitySize || parts.isUnfolded { return [.stage] + others }
        return parts.isAskingForPermission && usual.last == .stage ? others.flatMap { $0 == .words ? [.words, .stage] : [$0] } : usual
    }

    @ViewBuilder
    private func part(_ place: KitPlan.Place) -> some View {
        switch place {
        // whatever it draws beyond its place lies under the words
        case .stage: stage.zIndex(-1).layoutValue(key: IsStage.self, value: true).layoutValue(key: IsAtFoot.self, value: order.last == .stage)
        case .words:
            reading.opacity(isBare ? 0 : 1)
            parts.permission.opacity(isBare ? 0 : 1)
        case .keys: if let form = plan.keys, form.isInRow, showsKeys { KitKeys(parts: parts, form: form).besideStage().opacity(isBare ? 0 : 1).layoutValue(key: IsAtFoot.self, value: true) }
        case .ideas: if let style = plan.ideas { parts.ideas(textSize.isAccessibilitySize && style == .strip ? .cards : style).opacity(isBare ? 0 : 1) }
        }
    }

    /// Some keys stand around the stage and not in a row of their own. Large letters leave no room there.
    @ViewBuilder
    private var stage: some View {
        if let form = plan.keys, !form.isInRow, !textSize.isAccessibilitySize {
            KitKeys(parts: parts, form: form).environment(\.showsKeys, showsKeys)
        } else {
            parts.stage
        }
    }

    private var bar: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            parts.corner
        }
        .dynamicTypeSize(.large)
        .padding(.horizontal, max(20 - plan.margin, 0))
        .padding(.top, 4)
    }

    private var reading: some View {
        let alignment = parts.isLong ? .leading : plan.alignment
        return VStack(alignment: alignment.asHorizontal, spacing: 8) {
            // what went wrong is told apart from what worked by more than a sign
            if parts.flight.phase == .failed { Text(localized("Olmadı")).typeset(\.state).foregroundStyle(.alert) }
            parts.words
            parts.question
        }
        .multilineTextAlignment(alignment)
        .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment.asHorizontal, vertical: .top))
        // the largest letters of all would break words of a headline in two
        .dynamicTypeSize(...DynamicTypeSize.accessibility3)
    }

    /// Keys are for whoever has not said anything yet. They step aside for everything else, and for the first permission.
    private var showsKeys: Bool { parts.flight.phase == .idle && !parts.isAskingForPermission }

    /// Between a button that a thumb still finds and all the room that the look wants for it.
    private func stageHeights(on height: CGFloat) -> ClosedRange<CGFloat> {
        if parts.isUnfolded { return HomeParts.smallStage...HomeParts.smallStage }
        let most = switch parts.flight.phase {
        case .listening, .working: plan.share + 0.12
        case .asking: min(plan.share, 0.28)
        case .idle, .landed, .failed: parts.isAskingForPermission ? min(plan.share, 0.34) : parts.hasIdeas ? plan.share : plan.share + 0.16
        }
        return 88...max(height * (textSize.isAccessibilitySize ? 0.16 : most), 88)
    }
}

extension KitHome where Ground == EmptyView {
    /// For a look whose stage is a thing of its own.
    init(parts: HomeParts, plan: KitPlan) { self.init(parts: parts, plan: plan) { _, _ in EmptyView() } }
}

/// Quiets the ground where words stand.
private struct Calm: View {
    let strength: Double
    let place: CGRect
    @Environment(\.colors) private var colors
    private static let soft: CGFloat = 44

    var body: some View {
        let area = place.insetBy(dx: -Self.soft, dy: -Self.soft * 0.8)
        Rectangle()
            .fill(ShaderLibrary.bundle(.module).calm(.boundingRect, .float(Self.soft), .float(strength), .color(colors.ground)))
            .frame(width: area.width, height: area.height)
            .position(x: area.midX, y: area.midY)
    }
}

extension EnvironmentValues {
    /// Leaves out everything that lies on the ground and the stage, for whoever looks whether it can be read there.
    @Entry var isBare = false
    /// Draws the thing itself without a sign on it.
    @Entry var isEmblem = false
}

private struct IsStage: LayoutValueKey { static let defaultValue = false }
private struct IsAtFoot: LayoutValueKey { static let defaultValue = false }

/// A column in which the stage takes the room that everything else leaves over, within limits. What stands at the foot goes down as far
/// as there is room.
struct KitColumn: Layout {
    /// The column is at least this high.
    let room: CGFloat
    let spacing: CGFloat
    let stage: ClosedRange<CGFloat>

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        return CGSize(width: width, height: max(height(of: heights(of: subviews, over: width)), room))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let heights = heights(of: subviews, over: bounds.width)
        var (y, left) = (bounds.minY, max(bounds.height - height(of: heights), 0))
        for (subview, height) in zip(subviews, heights) {
            if subview[IsAtFoot.self] {
                y += left
                left = 0
            }
            subview.place(at: CGPoint(x: bounds.midX, y: y), anchor: .top, proposal: ProposedViewSize(width: bounds.width, height: height))
            y += height + spacing
        }
    }

    private func height(of heights: [CGFloat]) -> CGFloat { heights.reduce(0, +) + spacing * CGFloat(max(heights.count - 1, 0)) }

    private func heights(of subviews: Subviews, over width: CGFloat) -> [CGFloat] {
        let natural = subviews.map { $0[IsStage.self] ? 0 : $0.sizeThatFits(ProposedViewSize(width: width, height: nil)).height }
        let rest = min(max(room - height(of: natural), stage.lowerBound), stage.upperBound)
        return zip(subviews, natural).map { $0[IsStage.self] ? rest : $1 }
    }
}
