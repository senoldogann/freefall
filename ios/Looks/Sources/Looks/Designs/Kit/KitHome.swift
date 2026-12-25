import SwiftUI

/// How a 2027 look puts the parts on the screen.
enum KitLayout: Hashable {
    case column
    case editorial
    case orbit
    case thumb
    case strip
    case dock
    case tiles
    case rail
    case ink
    case pill
    case silk
    case capsule
    case eclipse
}

/// Shared homes. Each look still owns its stage, backdrop and badge; this only places the ready-made parts.
struct KitHome: View {
    let parts: HomeParts
    let layout: KitLayout
    var past: PastStyle = .strip
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        switch layout {
        case .column: column(alignment: .center)
        case .editorial: column(alignment: .leading)
        case .orbit: orbit
        case .thumb: thumb
        case .strip: strip
        case .dock: dock
        case .tiles: tiles
        case .rail: rail
        case .ink: ink
        case .pill: pill
        case .silk: silk
        case .capsule: capsule
        case .eclipse: eclipse
        }
    }

    private var bar: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            parts.settings
        }
        .dynamicTypeSize(.large)
        .padding(.horizontal, 20)
        .padding(.top, 4)
    }

    private func column(alignment: TextAlignment) -> some View {
        GeometryReader { area in
            Scrolling(fade: 40) {
                VStack(spacing: 16) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.38))
                    reading(alignment: alignment)
                    parts.permission
                    parts.past(past).padding(.top, 4)
                }
                .padding(.horizontal, textSize.isAccessibilitySize ? 14 : 20)
                .padding(.bottom, 28)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var orbit: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    let ring = orbitRing(in: area.size)
                    ZStack {
                        parts.stage.frame(width: ring * 0.52, height: ring * 0.52)
                        if showsKeys { OrbitKeys(parts: parts) }
                    }
                    .frame(width: ring, height: ring)
                    reading(alignment: .center)
                    parts.permission
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var thumb: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(alignment: .leading, spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.34))
                    reading(alignment: .leading)
                    parts.permission
                    keys { ThumbKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 18)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var strip: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.32))
                    reading(alignment: .leading)
                    parts.permission
                    keys { StripKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var dock: some View {
        GeometryReader { area in
            Scrolling(fade: 28) {
                VStack(spacing: 12) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.48))
                    reading(alignment: .center)
                    parts.permission
                    keys { DockKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 20)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var tiles: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.28))
                    reading(alignment: .leading)
                    parts.permission
                    keys { TileKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    /// The keys stand beside the stage and nothing moves when they step aside. Large letters leave no room beside it.
    private var rail: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage
                        .frame(height: stageHeight(in: area.size, share: 0.36))
                        .overlay(alignment: .leading) {
                            if showsKeys, !textSize.isAccessibilitySize { RailKeys(parts: parts) }
                        }
                    reading(alignment: .center)
                    parts.permission
                    if showsKeys, textSize.isAccessibilitySize { InkKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 12)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var ink: some View {
        iconColumn(keys: InkKeys(parts: parts), share: 0.4)
    }

    private var pill: some View {
        iconColumn(keys: PillKeys(parts: parts), share: 0.42)
    }

    private var silk: some View {
        iconColumn(keys: SilkKeys(parts: parts), share: 0.34)
    }

    private var capsule: some View {
        iconColumn(keys: CapsuleKeys(parts: parts), share: 0.4)
    }

    private var eclipse: some View {
        iconColumn(keys: EclipseKeys(parts: parts), share: 0.42)
    }

    private func iconColumn(keys: some View, share: Double) -> some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                VStack(spacing: 14) {
                    bar.zIndex(1)
                    parts.notices.zIndex(1)
                    parts.stage.frame(height: stageHeight(in: area.size, share: share))
                    reading(alignment: .center)
                    parts.permission
                    self.keys { keys }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    /// At the foot of the screen, where the thumb is. Large letters leave no room for that.
    @ViewBuilder
    private func keys(@ViewBuilder _ keys: () -> some View) -> some View {
        if showsKeys {
            Spacer(minLength: 6)
            keys()
        }
    }

    /// Keys stay while listening, as the 2027 drawings show, and step aside for a question, a job, or the first permission.
    private var showsKeys: Bool { parts.flight.phase != .asking && parts.flight.phase != .working && !parts.isAskingForPermission }

    private func reading(alignment: TextAlignment) -> some View {
        VStack(alignment: alignment == .leading ? .leading : .center, spacing: 10) {
            parts.words
            parts.question
        }
        .multilineTextAlignment(alignment)
        .frame(maxWidth: .infinity, alignment: alignment == .leading ? .leading : .center)
    }

    /// The permission card has to stay above the bar, also on the smaller phone.
    private func stageHeight(in area: CGSize, share: Double) -> CGFloat {
        if textSize.isAccessibilitySize { return 96 }
        if parts.isAskingForPermission { return max(area.height * 0.22, 96) }
        if parts.flight.phase == .asking { return max(area.height * 0.26, 110) }
        return max(area.height * share, 120)
    }

    /// The satellites sit on the ring, so the ring itself is the stage the tests measure against the bar.
    private func orbitRing(in area: CGSize) -> CGFloat {
        if textSize.isAccessibilitySize { return 180 }
        if parts.isAskingForPermission { return min(area.width * 0.58, 210) }
        if parts.flight.phase == .asking { return min(area.width * 0.64, 230) }
        return min(area.width * 0.78, 300)
    }
}

/// Four glass satellites on a ring around the stage.
private struct OrbitKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look

    var body: some View {
        GeometryReader { area in
            let side = min(area.size.width, area.size.height)
            let radius = max((side - 52) / 2, 36)
            ZStack {
                Circle().strokeBorder(.line, lineWidth: 1).frame(width: radius * 2, height: radius * 2)
                ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                    let angle = Double(index) / 4 * .pi * 2 - .pi / 2
                    parts.quickKey(key)
                        .surface(.control, in: .circle)
                        .offset(x: cos(angle) * radius, y: sin(angle) * radius)
                }
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .allowsHitTesting(true)
    }
}

/// Four round keys below each other.
private struct RailKeys: View {
    let parts: HomeParts

    var body: some View {
        VStack(spacing: 12) {
            ForEach(QuickRequest.usual) { key in
                parts.quickKey(key).surface(.control, in: .circle)
            }
        }
    }
}

/// Four keys on the arc that a thumb draws around the lower right corner.
private struct ThumbKeys: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if textSize.isAccessibilitySize { InkKeys(parts: parts) } else { arc }
    }

    private var arc: some View {
        ZStack(alignment: .bottomTrailing) {
            ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                let angle = Angle.degrees(4 + Double(index) * 28).radians
                parts.quickKey(key)
                    .surface(.control, in: .circle)
                    .offset(x: -cos(angle) * Self.reach, y: -sin(angle) * Self.reach)
            }
        }
        .frame(maxWidth: .infinity, alignment: .bottomTrailing)
        .frame(height: Self.reach + 52, alignment: .bottomTrailing)
    }

    private static let reach: CGFloat = 172
}

/// Four square keys in a row.
private struct StripKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 8) {
            ForEach(QuickRequest.usual) { key in
                parts.quickKey(key)
                    .frame(maxWidth: .infinity, minHeight: 56)
                    .surface(.control, in: look.corners[\.button])
            }
        }
    }
}

/// A thin floating dock.
private struct DockKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 18) {
            ForEach(QuickRequest.usual) { key in
                parts.quickKey(key)
            }
        }
        .padding(.horizontal, 22)
        .padding(.vertical, 8)
        .surface(.control, in: look.corners[\.control])
    }
}

/// An asymmetric bento of tiles. The talk button stays the stage above.
private struct TileKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 10) {
                tile(QuickRequest.usual[0])
                tile(QuickRequest.usual[1])
            }
            HStack(spacing: 10) {
                tile(QuickRequest.usual[2])
                tile(QuickRequest.usual[3])
            }
        }
    }

    private func tile(_ key: QuickRequest) -> some View {
        parts.quickKey(key)
            .frame(maxWidth: .infinity, minHeight: 72)
            .surface(.control, in: look.corners[\.card])
    }
}

/// Four quiet ink signs in a row.
private struct InkKeys: View {
    let parts: HomeParts
    var body: some View {
        HStack(spacing: 28) {
            ForEach(QuickRequest.usual) { key in
                parts.quickKey(key)
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// A compact pill of four signs, toward the trailing edge.
private struct PillKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look
    var body: some View {
        HStack {
            Spacer(minLength: 0)
            HStack(spacing: 14) {
                ForEach(QuickRequest.usual) { key in
                    parts.quickKey(key)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 6)
            .surface(.control, in: look.corners[\.control])
        }
    }
}

/// Four signs stepping down the leading edge.
private struct SilkKeys: View {
    let parts: HomeParts
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                parts.quickKey(key)
                    .padding(.leading, CGFloat(index) * 14)
            }
        }
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Four signs in a frosted capsule.
private struct CapsuleKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look
    var body: some View {
        HStack(spacing: 16) {
            ForEach(QuickRequest.usual) { key in
                parts.quickKey(key)
                    .background(Circle().fill(.quiet))
            }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 8)
        .surface(.control, in: .capsule)
    }
}

/// Four signs along a shallow lower arc.
private struct EclipseKeys: View {
    let parts: HomeParts
    var body: some View {
        HStack(alignment: .bottom, spacing: 22) {
            ForEach(Array(QuickRequest.usual.enumerated()), id: \.element.id) { index, key in
                parts.quickKey(key)
                    .offset(y: index == 0 || index == 3 ? 10 : 0)
            }
        }
        .frame(maxWidth: .infinity)
    }
}
