import SwiftUI

/// The page "Görünüm": one look as a phone, all of them in small below it, then letters and the icon. Nothing that is only looked
/// at changes the app. Its rows lead to an `AppearancePlace`.
public struct AppearanceScreen: View {
    private let state: AppearanceState
    private let actions: AppearanceActions
    /// Kept as long as the page is open.
    @State private var stills = Stills()
    @Environment(\.accessibilityReduceMotion) private var isStill

    private static let preview = "preview"

    public init(state: AppearanceState, actions: AppearanceActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        ScrollViewReader { page in
            PageScreen(localized("Görünüm")) {
                LookPreview(state: state, actions: actions).id(Self.preview)
                LookGallery(state: state, stills: stills, browse: actions.browse) { look in
                    actions.browse(state.browsing.viewing(look.id))
                    // back to the preview, if it is out of sight
                    withAnimation(isStill ? nil : .smooth(duration: 0.35)) { page.scrollTo(Self.preview) }
                }
                PageGroup(localized("Yazı")) {
                    LinkRow(RowLabel(localized("Yazı tipi")).value(state.taste.family?.name ?? localized("Görünüme göre")), to: AppearancePlace.family)
                    LinkRow(RowLabel(localized("Yazı boyutu")).value(state.taste.size.name), to: AppearancePlace.size)
                }
                if let icon = state.icon {
                    PageGroup { LinkRow(to: AppearancePlace.icon) { IconFace(icon: icon) } }
                }
            }
        }
    }
}

/// The icon as it is on the home screen.
private struct IconFace: View {
    let icon: IconState

    var body: some View {
        let look = Look.named(icon.current)
        HStack(spacing: PageMetrics.gap) {
            RowFace(RowLabel(localized("Uygulama simgesi")).detail(icon.followsLook ? localized("Görünümle birlikte değişir") : look.name))
            look.iconPicture.resizable().scaledToFit().frame(width: 44, height: 44)
        }
    }
}
