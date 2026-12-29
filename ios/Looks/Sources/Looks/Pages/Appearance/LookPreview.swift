import SwiftUI

/// The look that is being looked at, as a phone, and beside it what can be done with it. Only the button puts it on.
struct LookPreview: View {
    let state: AppearanceState
    let actions: AppearanceActions
    /// How often its motion was asked for. The first time it plays by itself.
    @State private var replays = 0
    @Environment(\.dynamicTypeSize) private var textSize

    private static let width: CGFloat = 176

    var body: some View {
        let look = state.viewed
        // very large words need the whole width
        let layout = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 20)) : AnyLayout(HStackLayout(alignment: .center, spacing: 20))
        layout {
            PlayedPicture(look: look, family: state.taste.family, replays: replays)
                .id(look.id)
                .environment(\.colorScheme, state.scheme(of: look))
                .modifier(PhoneFrame(corner: 25))
                .frame(width: Self.width, height: Self.width * HomePicture.screen.height / HomePicture.screen.width)
            VStack(alignment: .leading, spacing: 20) {
                LookTitle(look: look).padding(.horizontal, textSize.isAccessibilitySize ? PageMetrics.inset : 0)
                VStack(spacing: 8) {
                    if look.id == state.taste.look {
                        InUse()
                    } else {
                        MainButton(localized("Kullan")) { actions.use(look) }.accessibilityLabel(localized("Kullan: \(look.name)"))
                    }
                    replayButton
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .onChange(of: look.id) { replays = 0 }
    }

    private var replayButton: some View {
        Button { replays += 1 } label: {
            HStack(spacing: 8) {
                Sign(.play).typeset(\.body).capped(\.body)
                PageText(localized("Canlandır"), \.body)
            }
            .foregroundStyle(.signalText)
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(localized("Hareketini göster"))
    }
}

/// Its icon, its name and what it is like.
private struct LookTitle: View {
    let look: Look

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            look.iconPicture.resizable().scaledToFit().frame(width: 44, height: 44).padding(.bottom, 6)
            PageText(look.name) { Cut($0.question.family, .title2, .semibold) }.accessibilityAddTraits(.isHeader)
            PageText(motto, \.detail).foregroundStyle(.soft)
        }
    }

    /// Says it when the look does not follow the phone.
    private var motto: String {
        switch look.scheme {
        case .light: localized("\(look.motto) Hep açık renkli.")
        case .dark: localized("\(look.motto) Hep koyu renkli.")
        default: look.motto
        }
    }
}

/// Stands where the button would be.
private struct InUse: View {
    var body: some View {
        HStack(spacing: 8) {
            Sign(.check).typeset(\.heading).capped(\.heading).foregroundStyle(.signalText)
            PageText(localized("Kullanılıyor"), \.heading)
        }
        .frame(maxWidth: .infinity, minHeight: PageMetrics.rowHeight)
        .accessibilityElement(children: .combine)
    }
}

/// The main screen of a look, which plays a made-up request once by itself.
private struct PlayedPicture: View {
    let look: Look
    let family: Family?
    let replays: Int
    @State private var state = Rehearsal.still
    @Environment(\.accessibilityReduceMotion) private var isStill

    var body: some View { HomePicture(look: look, family: family, state: state).task(id: replays) { await play() } }

    private func play() async {
        state = Rehearsal.still
        guard replays > 0 || !isStill else { return }
        // stops at once when another look is chosen or the page is left
        if replays == 0 { guard (try? await Task.sleep(for: .seconds(0.7))) != nil else { return } }
        for (moment, length) in Rehearsal.moments {
            state = moment
            guard (try? await Task.sleep(for: length)) != nil else { return }
        }
    }
}

/// The edge of a phone around its screen.
struct PhoneFrame: ViewModifier {
    let corner: CGFloat

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: corner, style: .continuous)
        content.clipShape(shape).overlay { shape.strokeBorder(.line, lineWidth: 1) }
    }
}
