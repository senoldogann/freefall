import SwiftUI

/// Before something from the vault is used: what for, where and which. First he presses, then iOS asks for his face, and its window does not say
/// what for. So everything he agrees to stands here.
public struct VaultApprovalScreen: View {
    private let request: VaultRequest
    /// Why his face was not taken, if he may try once more.
    private let trouble: String?
    private let answer: (Bool) -> Void
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize

    public init(request: VaultRequest, trouble: String?, answer: @escaping (Bool) -> Void) {
        self.request = request
        self.trouble = trouble
        self.answer = answer
    }

    public var body: some View {
        // where words are very large they need the page for themselves
        let isLarge = textSize.isAccessibilitySize
        VStack(spacing: 0) {
            Scrolling(fade: 24) {
                VStack(alignment: .leading, spacing: 20) {
                    HStack(alignment: .top, spacing: 12) {
                        VStack(alignment: .leading, spacing: 4) {
                            PageText(localized("Onayın gerekiyor"), \.state).foregroundStyle(.signalText)
                            // a little smaller than the name of a page, because it takes a whole sentence
                            PageText(request.question) { Cut($0.question.family, .title2, .bold) }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        // small, because what he agrees to needs the room
                        if !isLarge { look.drawing.anyBadge(Self.flight).frame(width: 60, height: 60).accessibilityHidden(true) }
                    }
                    .padding(.horizontal, PageMetrics.inset)
                    if let trouble { PageGroup { StatusLine(.warning, trouble, tone: .urgent) } }
                    details
                    // very large words fill more than the page, and nobody may agree to what he has not seen
                    if isLarge { buttons(isLarge) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 20)
                .padding(.bottom, 24)
            }
            if !isLarge { buttons(isLarge) }
        }
        .padding(.horizontal, PageMetrics.margin)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { Rectangle().fill(.page).ignoresSafeArea() }
        // the foot of a g in the last line is drawn whole in every look
        .textRenderer(InkLetters())
    }

    private var details: some View {
        PageGroup(nil, note: localized("İzin yalnız bu istek ve bu yer için. Her biri bir kez yazılır.")) {
            ValueRow(RowLabel(localized("Nereye")).sign(.globe).value(request.place.breakingAtDots))
            ValueRow(RowLabel(localized("Kasadan")).sign(.key).value(request.parts))
            ValueRow(RowLabel(localized("Yapay zekâ")).sign(.brain).value(localized("Bunları görmez")))
            ValueRow(RowLabel(localized("Senin isteğin")).sign(.microphone).detail("“\(request.request)”"))
        }
    }

    private func buttons(_ isLarge: Bool) -> some View {
        let row = isLarge ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
        return row {
            button(localized("Vazgeç")) { answer(false) }.background(.card, in: look.corners[\.control]).overlay { look.corners[\.control].strokeBorder(.line, lineWidth: 1) }
            button(localized("Face ID ile onayla")) { answer(true) }.foregroundStyle(.onDeep).background(.deep, in: look.corners[\.control])
        }
    }

    private static var flight: Flight { Flight(phase: .asking, altitude: 0.2, heard: "", status: "", inquiry: nil) }

    private func button(_ title: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { PageText(title, \.heading).frame(maxWidth: .infinity, minHeight: 54).contentShape(.rect) }.buttonStyle(.plain)
    }
}
