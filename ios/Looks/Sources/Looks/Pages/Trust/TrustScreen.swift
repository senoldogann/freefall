import SwiftUI

/// The page "Ne kadar sorayım?": three modes, of which the one that holds is checked. Full trust is not given by a touch on its
/// row, that only shows for how long it would last and the button that looks at the owner's face. Leads to a `TrustPlace`.
public struct TrustScreen: View {
    private let state: TrustState
    @Binding private var span: TrustSpan
    private let actions: TrustActions
    @State private var isOffering: Bool
    @Environment(\.accessibilityReduceMotion) private var isStill

    /// `isOffering` is whether what full trust needs is seen at first.
    public init(state: TrustState, span: Binding<TrustSpan>, isOffering: Bool, actions: TrustActions) {
        self.state = state
        _span = span
        self.actions = actions
        _isOffering = State(initialValue: isOffering)
    }

    public var body: some View {
        PageScreen(localized("Ne kadar sorayım?")) {
            if state.mode == .full { given }
            PageGroup(nil, note: isOffered ? Self.limits(endsByItself: span != .open) : nil) {
                ForEach(TrustMode.allCases) { mode in
                    ChoiceRow(RowLabel(mode.name).detail(mode.promise), isChosen: mode == state.mode) { choose(mode) }
                }
                if isOffered {
                    StatusLine(.warning, Self.warning, tone: .urgent)
                    PickRow(RowLabel(localized("Süre")), options: TrustSpan.allCases, choice: $span) { $0.name }
                    ButtonRow(RowLabel(localized("Face ID ile tam yetki ver")), action: actions.giveFullTrust)
                }
            }
            PageGroup { LinkRow(RowLabel(localized("Ne zaman sorarım?")), to: TrustPlace.table) }
            lockedPhone
        }
        .onChange(of: state.mode) { isOffering = false }
    }

    private static var warning: String { localized("Mesaj gönderirken, ararken ve silerken de onayını beklemem. İstemediğin bir şeyi yine yapmam.") }

    private var isOffered: Bool { isOffering && state.mode != .full }

    private func choose(_ mode: TrustMode) {
        withAnimation(isStill ? nil : .snappy(duration: 0.25)) { isOffering = mode == .full && state.mode != .full && !isOffering }
        if mode != .full { actions.choose(mode) }
    }

    /// How it ends, and where it never counts.
    private static func limits(endsByItself: Bool) -> String {
        (endsByItself ? localized("Süre dolunca Akıllı'ya dönerim.") : localized("Kendiliğinden bitmez.")) + " " + localized("Planlanmış işlerde tam yetkiyi hiç kullanmam.")
    }

    private var given: some View {
        PageGroup(nil, note: Self.limits(endsByItself: state.end != nil)) {
            HeroRow(.warning, title: localized("Tam yetki açık"), detail: state.end.map { localized("Bitiş \($0)") } ?? localized("Sen bitirene kadar"), tone: .urgent)
            StatusLine(.warning, Self.warning, tone: .urgent)
            ButtonRow(RowLabel(localized("Akıllı'ya dön")), action: actions.endFullTrust)
        }
    }

    private var lockedPhone: some View {
        PageGroup(localized("Kilitli telefon"), note: (state.opensWhenAsked ? "" : localized("Kapalıyken yalnızca alarm, sayaç, anımsatıcı, saat ve hava işlerini yaparım.") + " ") + localized("Planladığın işler için kilidi zaten ben açarım.")) {
            SwitchRow(RowLabel(localized("Sesli istekte kilidi aç")), isOn: Binding { state.opensWhenAsked } set: { actions.letOpen($0) })
            StatusLine(
                .warning, state.opensWhenAsked ? localized("Telefonunu eline alan herkes konuşarak iş yaptırabilir.") : localized("Açarsan telefonunu eline alan herkes konuşarak iş yaptırabilir."),
                tone: state.opensWhenAsked ? .urgent : .calm
            )
        }
    }
}

/// The page "Ne zaman sorarım?": what each mode means for the steps that have a consequence.
public struct TrustTableScreen: View {
    private let mode: TrustMode

    public init(mode: TrustMode) { self.mode = mode }

    public var body: some View {
        PageScreen(localized("Ne zaman sorarım?")) {
            PageGroup(nil, note: localized("Parolanı ve güvenlik ayarlarını yalnızca sen değiştirirsin.")) { Comparison(mode: mode) }
        }
    }
}

/// The three modes side by side. The column of the one that holds stands out.
private struct Comparison: View {
    let mode: TrustMode
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if textSize.isAccessibilitySize {
            ForEach(RiskyStep.allCases) { ValueRow(RowLabel($0.name).detail($0.spoken)) }
        } else {
            Grid(horizontalSpacing: 0, verticalSpacing: 0) {
                // nine equal parts: three for the words, two for each mode
                GridRow { ForEach(0..<9, id: \.self) { _ in Color.clear.frame(height: 0) } }.accessibilityHidden(true)
                GridRow {
                    Color.clear.frame(height: 1).gridCellColumns(3)
                    ForEach(TrustMode.allCases) { column in head(of: column) }
                }
                .accessibilityHidden(true)
                ForEach(RiskyStep.allCases) { step in
                    Rectangle().fill(.line).frame(height: 1).accessibilityHidden(true)
                    GridRow {
                        PageText(step.name, \.detail)
                            .padding(.leading, PageMetrics.inset)
                            .padding(.trailing, 8)
                            .padding(.vertical, 12)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .gridCellColumns(3)
                            .accessibilityValue(step.spoken)
                        ForEach(TrustMode.allCases) { column in cell(step.answer(in: column).words, in: column).accessibilityHidden(true) }
                    }
                }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// With a check, because in some looks the ground of the column is that of the others.
    private func head(of column: TrustMode) -> some View {
        VStack(spacing: 4) {
            Sign(.check).typeset(\.detail).foregroundStyle(.signalText).opacity(column == mode ? 1 : 0)
            PageText(column.shortName, \.label)
        }
        .modifier(InColumn(isChosen: column == mode))
    }

    private func cell(_ text: String, in column: TrustMode) -> some View { PageText(text, \.detail).modifier(InColumn(isChosen: column == mode)) }
}

private struct InColumn: ViewModifier {
    let isChosen: Bool

    func body(content: Content) -> some View {
        content
            .multilineTextAlignment(.center)
            .foregroundStyle(isChosen ? .ink : .soft)
            .padding(.horizontal, 4)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background { if isChosen { Rectangle().fill(.quiet) } }
            .gridCellColumns(2)
    }
}
