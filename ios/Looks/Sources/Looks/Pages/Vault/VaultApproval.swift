import SwiftUI

/// Before something from the vault is used: what for, where and which. All approvals of the vault look the same. First he
/// presses, then iOS asks for his face, and its window does not say what for. So everything he agrees to stands here.
struct VaultApproval<Title: View, Details: View>: View {
    let yes: String
    @ViewBuilder let title: Title
    @ViewBuilder let details: Details
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // where words are very large they need the page for themselves
        let isLarge = textSize.isAccessibilitySize
        VStack(spacing: 0) {
            Scrolling(fade: 24) {
                VStack(alignment: .leading, spacing: 20) {
                    HStack(alignment: .top, spacing: 12) {
                        VStack(alignment: .leading, spacing: 4) {
                            PageText("Onayın gerekiyor", \.state).foregroundStyle(.signalText)
                            title
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        // small, because what he agrees to needs the room
                        if !isLarge { look.drawing.anyBadge(Self.flight).frame(width: 60, height: 60).accessibilityHidden(true) }
                    }
                    .padding(.horizontal, PageMetrics.inset)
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

    private func buttons(_ isLarge: Bool) -> some View {
        let row = isLarge ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
        return row {
            button("Vazgeç").background(.card, in: look.corners[\.control]).overlay { look.corners[\.control].strokeBorder(.line, lineWidth: 1) }
            button(yes).foregroundStyle(.onDeep).background(.deep, in: look.corners[\.control])
        }
    }

    private static var flight: Flight { Flight(phase: .asking, altitude: 0.2, heard: "", status: "", inquiry: nil) }

    private func button(_ title: String) -> some View {
        Button {} label: { PageText(title, \.heading).frame(maxWidth: .infinity, minHeight: 54).contentShape(.rect) }.buttonStyle(.plain)
    }
}

/// Before a purchase: goods, amount, shop, card and address. One approval stands for writing the card and for the last press.
public struct VaultPayScreen: View {
    private let purchase: VaultPurchase
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize

    public init(purchase: VaultPurchase) { self.purchase = purchase }

    public var body: some View {
        VaultApproval(yes: "Face ID ile öde") {
            Text(purchase.amount).typeset(Cut(look.type.question.family, .largeTitle, .bold)).dynamicTypeSize(textSize.isAccessibilitySize ? .accessibility2 : .accessibility1).lineLimit(1).minimumScaleFactor(0.6).fixedSize(horizontal: false, vertical: true)
            PageText(purchase.shop, \.heading)
            PageText(purchase.place, \.body).foregroundStyle(.soft)
        } details: {
            PageGroup(nil, note: "Sepet, tutar, mağaza, kart ya da adres değişirse yeniden sorarım.") {
                ValueRow(RowLabel("Kart").sign(.card).value("\(purchase.card) •••• \(purchase.cardEnding)"))
                ValueRow(RowLabel("Teslimat: \(purchase.address)").sign(.house).detail(purchase.street))
                ValueRow(RowLabel("Senin isteğin").sign(.microphone).detail("“\(purchase.request)”"))
            }
            PageGroup("Sepet") { ForEach(purchase.goods, id: \.name) { ValueRow(RowLabel($0.name).value($0.price)) } }
        }
    }
}

/// The question, a little smaller than the name of a page, because it takes a whole sentence.
private struct ApprovalQuestion: View {
    let text: String

    var body: some View { PageText(text) { Cut($0.question.family, .title2, .bold) } }
}

/// Before a job that needs a login.
public struct VaultSignInScreen: View {
    private let signIn: VaultSignIn

    public init(signIn: VaultSignIn) { self.signIn = signIn }

    public var body: some View {
        VaultApproval(yes: "Face ID ile onayla") {
            ApprovalQuestion(text: signIn.question)
        } details: {
            PageGroup(nil, note: "İzin yalnız bu iş için; iş bitince biter.") {
                ValueRow(RowLabel("Site").sign(.globe).value(signIn.place))
                ValueRow(RowLabel("Kasadan").sign(.key).value("Kullanıcı adı ve parola"))
                ValueRow(RowLabel("Claude ve Mac").sign(.brain).value("Bunları görmez"))
                ValueRow(RowLabel("Senin isteğin").sign(.microphone).detail("“\(signIn.request)”"))
            }
        }
    }
}

/// Before a login may be used without being asked for each time. The danger is told where he agrees to it.
public struct VaultFreedomScreen: View {
    private let question: String
    private let place: String

    public init(question: String, place: String) {
        self.question = question
        self.place = place
    }

    public var body: some View {
        VaultApproval(yes: "Face ID ile izin ver") {
            ApprovalQuestion(text: question)
        } details: {
            PageGroup { HeroRow(.warning, title: "Mac'in ele geçirilirse risk var", detail: "Mac'ini ele geçiren biri, sana sormadan bu hesaba girebilir.", tone: .urgent) }
            PageGroup(nil, note: "Kasa'nın en üstündeki “Hep sor” ile geri alırsın.") {
                ValueRow(RowLabel("Site").sign(.globe).value(place))
                ValueRow(RowLabel("Onayladığın planlı işler").sign(.calendar).value("Sormam"))
                ValueRow(RowLabel("Başka her iş").sign(.hand).value("Sorarım"))
                ValueRow(RowLabel("Ödeme").sign(.card).value("Hep sorarım"))
            }
        }
    }
}
