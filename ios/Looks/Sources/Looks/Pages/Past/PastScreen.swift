import SwiftUI

/// The page "Geçmiş": what was asked, by day, and what came of it.
public struct PastScreen: View {
    private let state: PastState
    private let actions: PastActions
    @Environment(\.calendar) private var calendar

    public init(state: PastState, actions: PastActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        PageScreen(localized("Geçmiş")) {
            let days = state.days(in: calendar)
            if state.entries.isEmpty {
                PageGroup { HeroRow(.history, title: localized("Henüz bir şey istemedin"), detail: localized("İsteklerin ve cevapları burada durur."), tone: .calm) }
            } else if days.isEmpty {
                PageNote(localized("Böyle bir istek yok."))
            } else {
                ForEach(days) { day in
                    PageGroup(day.name) {
                        ForEach(day.entries) { entry in
                            PastRow(entry: entry, time: PastState.time(of: entry.date, in: calendar), isOpen: entry.id == state.opened, isBusy: state.isBusy, actions: actions)
                        }
                    }
                }
                if state.entries.count >= PastState.most { PageNote(localized("Son \(PastState.most) isteğini saklarım.")) }
            }
        }
    }
}

/// The request and the beginning of its result. A touch unfolds the whole of it, the sign at the end asks for the same again.
private struct PastRow: View {
    let entry: PastRequest
    let time: String
    let isOpen: Bool
    let isBusy: Bool
    let actions: PastActions
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.accessibilityReduceMotion) private var isStill

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                Button { withAnimation(isStill ? nil : .snappy(duration: 0.25)) { actions.toggle(entry) } } label: {
                    face.padding(.leading, PageMetrics.inset).padding(.vertical, 12).frame(maxWidth: .infinity, minHeight: PageMetrics.rowHeight, alignment: .leading)
                }
                .buttonStyle(RowStyle())
                .accessibilityValue(isOpen ? localized("Açık") : localized("Kapalı"))
                if entry.asker == nil {
                    Button { actions.again(entry) } label: {
                        Sign(.again).typeset(\.heading).dynamicTypeSize(...DynamicTypeSize.xxxLarge).foregroundStyle(.signalText).frame(width: 56, height: PageMetrics.rowHeight)
                    }
                    .buttonStyle(RowStyle())
                    .disabled(isBusy)
                    .accessibilityLabel(localized("Yeniden yap: \(entry.request)"))
                }
            }
            if isOpen { opened.transition(.opacity) }
        }
        .contentShape(.rect)
        #if os(iOS)
        .swipeActions { Button(role: .destructive) { actions.remove(entry) } label: { Label { Text(localized("Sil")) } icon: { Sign(.trash) } } }
        #endif
    }

    private var face: some View {
        // very large words need the whole width
        let layout = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 14))
        return layout {
            PageText(time, \.detail).monospacedDigit().foregroundStyle(.soft)
            VStack(alignment: .leading, spacing: 3) {
                if let asker = entry.asker { PageText(asker, \.detail).foregroundStyle(.soft) }
                PageText(entry.request, isOpen ? \.heading : \.body)
                if !isOpen { outcome }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    @ViewBuilder
    private var outcome: some View {
        // what went wrong is told apart by more than a colour
        if entry.hasWorked {
            PageText(Markdown.opening(entry.result), \.detail).foregroundStyle(.soft).lineLimit(2)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Sign(.warning).typeset(\.detail).capped(\.detail)
                // the end of it says what he can do
                PageText(entry.result, \.detail)
            }
            .foregroundStyle(.warning)
        }
    }

    private var opened: some View {
        let answer = Answer(entry.result, to: entry.request)
        return VStack(alignment: .leading, spacing: 14) {
            // an answer that begins with its list has no sentence above it
            if let first = answer.unfolded.map(\.headline) ?? answer.essence { Text(first).typeset(\.body).foregroundStyle(entry.hasWorked ? .ink : .warning) }
            if let under = answer.unfolded { AnswerBlocks(blocks: under.blocks) }
            // very large words stand one below the other
            let keys = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(spacing: 24))
            keys {
                key(localized("Kopyala"), .copy) { actions.copy(entry) }.foregroundStyle(.signalText)
                if entry.hasSteps { key(localized("Adımlar"), .list) { actions.steps(entry) }.foregroundStyle(.signalText) }
                key(localized("Sil"), .trash) { actions.remove(entry) }.foregroundStyle(.danger)
            }
        }
        .capped(\.body)
        .frame(maxWidth: .infinity, alignment: .leading)
        .modifier(BelowRequest(time: time))
        .padding(.horizontal, PageMetrics.inset)
        .padding(.bottom, 4)
    }

    /// Leaves the column of the time free, so that the answer begins where the request does.
    private struct BelowRequest: ViewModifier {
        let time: String
        @Environment(\.dynamicTypeSize) private var textSize

        func body(content: Content) -> some View {
            if textSize.isAccessibilitySize {
                content
            } else {
                HStack(alignment: .top, spacing: 14) {
                    PageText(time, \.detail).monospacedDigit().hidden()
                    content
                }
            }
        }
    }

    private func key(_ name: String, _ glyph: Glyph, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 7) {
                Sign(glyph).typeset(\.label).capped(\.label)
                PageText(name, \.label)
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
