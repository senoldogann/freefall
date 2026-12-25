#if os(macOS)
import Looks
import SwiftUI

/// The Dynamic Island and the lock screen as far as the Mac can show them: our own views in Apple's measures for a screen of
/// 430 by 932 points, the nearest that the Human Interface Guidelines list. iOS itself arranges the real one.
public struct IslandSheet: View {
    private let outfit: Outfit

    public static var size: CGSize { CGSize(width: 1360, height: 1040) }

    public init(outfit: Outfit) { self.outfit = outfit }

    public var body: some View {
        VStack(spacing: 30) {
            ForEach([[Phase.idle, .listening, .working], [.asking, .landed, .failed]], id: \.self) { row in
                HStack(alignment: .top, spacing: 30) { ForEach(row, id: \.self) { Everywhere(state: Samples.island($0, outfit)) } }
            }
        }
        .padding(20)
        .frame(width: Self.size.width, height: Self.size.height, alignment: .top)
        .background { LinearGradient(colors: [Color(white: 0.75), Color(white: 0.35)], startPoint: .top, endPoint: .bottom) }
        .environment(\.locale, Locale(identifier: "tr_TR"))
    }
}

/// One state in every place where iOS shows it.
private struct Everywhere: View {
    let state: IslandState

    var body: some View {
        VStack(spacing: 14) {
            HStack(spacing: 12) {
                ForEach([20, 24, 32, 48], id: \.self) { IslandBadge(state: state, size: $0).onIsland(wearing: state.outfit) }
                MinimalIsland(state: state)
                CompactIsland(state: state)
            }
            .padding(10)
            .background(.black, in: .rect(cornerRadius: 20))
            ExpandedIsland(state: state)
            LockScreenCard(state: state, isDark: false)
            LockScreenCard(state: state, isDark: true)
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

private struct MinimalIsland: View {
    let state: IslandState

    var body: some View {
        IslandMinimal(state: state).onIsland(wearing: state.outfit).frame(width: 37, height: 37).background(.black, in: .circle)
            .overlay { Circle().strokeBorder(state.outfit.keyline.opacity(0.5)) }
    }
}

private struct CompactIsland: View {
    let state: IslandState

    var body: some View {
        HStack {
            IslandBadge(state: state, size: 24)
            Spacer()
            IslandMark(phase: state.phase)
        }
        .onIsland(wearing: state.outfit)
        .padding(.horizontal, 7)
        .frame(width: 160, height: 37)
        .background(.black, in: .capsule)
        .overlay { Capsule().strokeBorder(state.outfit.keyline.opacity(0.5)) }
    }
}

struct ExpandedIsland: View {
    let state: IslandState

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 8) {
                IslandLeading(state: state)
                // the camera is above the middle
                IslandCenter(state: state).padding(.top, state.phase == .asking ? 0 : 24)
                Spacer(minLength: 0)
                if state.phase == .listening || state.phase == .working { IslandButtonLabel(.stop) }
            }
            .frame(minHeight: 20, alignment: .top)
            .padding(.bottom, state.phase == .asking ? 8 : 0)
            IslandBottom(state: state) { SampleAnswers(yes: state.inquiry?.yes ?? "") }
        }
        .onIsland(wearing: state.outfit)
        .padding(.horizontal, 18)
        .padding(.top, 13)
        .padding(.bottom, 16)
        .frame(width: 408)
        .background(.black, in: .rect(cornerRadius: 44))
    }
}

struct LockScreenCard: View {
    let state: IslandState
    let isDark: Bool

    var body: some View {
        let outfit = Outfit(look: state.outfit.look, family: state.outfit.family, isDark: isDark)
        LockCard(state: state) { IslandButtonLabel(.stop) } answers: { SampleAnswers(yes: state.inquiry?.yes ?? "") }
            .onCard(wearing: outfit)
            .frame(width: 408)
            .background(outfit.color(\.lock, .standard), in: .rect(cornerRadius: 28))
    }
}

struct SampleAnswers: View {
    let yes: String

    var body: some View {
        HStack(spacing: 10) {
            IslandAnswerLabel("Vazgeç", isYes: false)
            IslandAnswerLabel(yes, isYes: true)
        }
    }
}
#endif
