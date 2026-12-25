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
        case .column: column(alignment: .center, numbered: false)
        case .editorial: column(alignment: .leading, numbered: true)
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

    private func column(alignment: TextAlignment, numbered: Bool) -> some View {
        GeometryReader { area in
            Scrolling(fade: 40) {
                VStack(spacing: 16) {
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.38))
                    reading(alignment: alignment, numbered: numbered)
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
                    bar
                    parts.notices
                    let ring = orbitRing(in: area.size)
                    ZStack {
                        parts.stage.frame(width: ring * 0.52, height: ring * 0.52)
                        if showsKeys { OrbitKeys(parts: parts) }
                    }
                    .frame(width: ring, height: ring)
                    reading(alignment: .center, numbered: false)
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
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.34))
                    reading(alignment: .leading, numbered: false)
                    parts.permission
                    if showsKeys { ThumbKeys(parts: parts) }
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
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.32))
                    reading(alignment: .leading, numbered: false)
                    parts.permission
                    if showsKeys { StripKeys(parts: parts) }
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
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.48))
                    reading(alignment: .center, numbered: false)
                    parts.permission
                    if showsKeys { DockKeys(parts: parts) }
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
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: 0.28))
                    reading(alignment: .leading, numbered: false)
                    parts.permission
                    if showsKeys { TileKeys(parts: parts) }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    private var rail: some View {
        GeometryReader { area in
            Scrolling(fade: 36) {
                HStack(alignment: .top, spacing: 8) {
                    if showsKeys {
                        VStack(spacing: 12) {
                            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                                parts.quickKey(item).surface(.control, in: .circle)
                            }
                        }
                        .padding(.top, 72)
                    }
                    VStack(spacing: 14) {
                        bar
                        parts.notices
                        parts.stage.frame(height: stageHeight(in: area.size, share: 0.36))
                        reading(alignment: .center, numbered: false)
                        parts.permission
                        parts.past(.history)
                    }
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
                    bar
                    parts.notices
                    parts.stage.frame(height: stageHeight(in: area.size, share: share))
                    reading(alignment: .center, numbered: false)
                    parts.permission
                    if showsKeys { keys }
                    parts.past(.history)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 24)
                .frame(minHeight: area.size.height, alignment: .top)
            }
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    /// Keys stay while listening, as the 2027 drawings show, and step aside for a question, a job, or the first permission.
    private var showsKeys: Bool { parts.flight.phase != .asking && parts.flight.phase != .working && !parts.isAskingForPermission }

    private func reading(alignment: TextAlignment, numbered: Bool) -> some View {
        VStack(alignment: alignment == .leading ? .leading : .center, spacing: 10) {
            if numbered {
                Text("01").typeset(\.label).foregroundStyle(.soft)
            }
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
                ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { index, item in
                    let angle = Double(index) / 4 * .pi * 2 - .pi / 2
                    parts.quickKey(item)
                        .surface(.control, in: .circle)
                        .offset(x: cos(angle) * radius, y: sin(angle) * radius)
                }
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .allowsHitTesting(true)
    }
}

/// An arc of keys in the lower right, around the thumb.
private struct ThumbKeys: View {
    let parts: HomeParts

    var body: some View {
        HStack(alignment: .bottom, spacing: 10) {
            Spacer(minLength: 0)
            VStack(alignment: .trailing, spacing: 10) {
                HStack(spacing: 10) {
                    ForEach(Array(QuickKeys.items.prefix(3).enumerated()), id: \.offset) { _, item in
                        parts.quickKey(item).surface(.control, in: .circle)
                    }
                }
                parts.quickKey(QuickKeys.items[3]).surface(.control, in: .circle)
            }
        }
        .padding(.trailing, 4)
    }
}

/// Four square keys in a row.
private struct StripKeys: View {
    let parts: HomeParts
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 8) {
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                parts.quickKey(item, prominent: item.glyph == .microphone)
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
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                parts.quickKey(item)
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
                tile(QuickKeys.items[0], wide: true)
                tile(QuickKeys.items[1], wide: false)
            }
            HStack(spacing: 10) {
                tile(QuickKeys.items[2], wide: false)
                tile(QuickKeys.items[3], wide: true)
            }
        }
    }

    private func tile(_ item: (glyph: Glyph, title: String, request: String?), wide: Bool) -> some View {
        parts.quickKey(item)
            .frame(maxWidth: .infinity, minHeight: wide ? 72 : 72)
            .surface(.control, in: look.corners[\.card])
    }
}

/// Four quiet ink signs in a row.
private struct InkKeys: View {
    let parts: HomeParts
    var body: some View {
        HStack(spacing: 28) {
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                parts.quickKey(item)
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
                ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                    parts.quickKey(item)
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
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { index, item in
                parts.quickKey(item)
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
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { _, item in
                parts.quickKey(item)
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
            ForEach(Array(QuickKeys.items.enumerated()), id: \.offset) { index, item in
                parts.quickKey(item)
                    .offset(y: index == 0 || index == 3 ? 10 : 0)
            }
        }
        .frame(maxWidth: .infinity)
    }
}
