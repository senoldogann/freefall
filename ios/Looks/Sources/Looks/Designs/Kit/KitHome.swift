import SwiftUI

/// How a 2027 look puts the parts on the screen: every look has a plan of its own.
struct KitPlan {
    /// What stands below what. The bar and the notices come first, the controls last, and what iOS has to be asked for follows the words.
    enum Place { case stage, words, keys, past }

    let order: [Place]
    let alignment: TextAlignment
    /// How much of the screen the stage gets while there is little to read. It gives way to a long answer, and grows while the owner
    /// speaks.
    let share: Double
    let keys: KitKeys.Form?
    let past: PastStyle
    let margin: CGFloat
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

    var body: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                KitColumn(room: area.size.height - foot, spacing: 14, stage: stageHeights(on: area.size.height)) {
                    bar
                    parts.notices.multilineTextAlignment(plan.alignment).frame(maxWidth: .infinity, alignment: Alignment(horizontal: plan.alignment.asHorizontal, vertical: .top))
                    ForEach(plan.order, id: \.self) { place in part(place) }
                }
                .padding(.horizontal, plan.margin)
                .padding(.bottom, foot)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
        .backgroundPreferenceValue(PlacedParts.self) { placed in
            GeometryReader { area in
                if let stage = placed[.stage]?.first {
                    Running(flight: parts.flight, level: parts.level, rate: look.motion.stageRate.inPhase(parts.flight.phase)) { flight in ground(flight, area[stage]) }
                }
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }

    private var foot: CGFloat { 20 }

    @ViewBuilder
    private func part(_ place: KitPlan.Place) -> some View {
        switch place {
        // whatever it draws beyond its place lies under the words
        case .stage: stage.zIndex(-1).layoutValue(key: IsStage.self, value: true).layoutValue(key: IsAtFoot.self, value: plan.order.last == .stage)
        case .words:
            reading
            parts.permission
        case .keys: if let form = plan.keys, form.isInRow, showsKeys { KitKeys(parts: parts, form: form).layoutValue(key: IsAtFoot.self, value: true) }
        case .past: parts.past(textSize.isAccessibilitySize && plan.past == .strip ? .cards : plan.past)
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
            parts.settings
        }
        .dynamicTypeSize(.large)
        .padding(.horizontal, max(20 - plan.margin, 0))
        .padding(.top, 4)
    }

    private var reading: some View {
        VStack(alignment: plan.alignment.asHorizontal, spacing: 8) {
            // what went wrong is told apart from what worked by more than a sign
            if parts.flight.phase == .failed { Text("Olmadı").typeset(\.state).foregroundStyle(.alert) }
            parts.words
            parts.question
        }
        .multilineTextAlignment(plan.alignment)
        .frame(maxWidth: .infinity, alignment: Alignment(horizontal: plan.alignment.asHorizontal, vertical: .top))
        // the largest letters of all would break words of a headline in two
        .dynamicTypeSize(...DynamicTypeSize.accessibility3)
    }

    /// Keys step aside for a question, for a job, and for the first permission.
    private var showsKeys: Bool { parts.flight.phase != .asking && parts.flight.phase != .working && !parts.isAskingForPermission }

    /// Between a button that a thumb still finds and all the room that the look wants for it.
    private func stageHeights(on height: CGFloat) -> ClosedRange<CGFloat> {
        let most = switch parts.flight.phase {
        case .listening, .working: plan.share + 0.12
        case .asking: min(plan.share, 0.28)
        case .idle, .landed, .failed: parts.isAskingForPermission ? min(plan.share, 0.34) : plan.share
        }
        return 88...max(height * (textSize.isAccessibilitySize ? 0.16 : most), 88)
    }
}

extension KitHome where Ground == EmptyView {
    /// For a look whose stage is a thing of its own.
    init(parts: HomeParts, plan: KitPlan) { self.init(parts: parts, plan: plan) { _, _ in EmptyView() } }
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
