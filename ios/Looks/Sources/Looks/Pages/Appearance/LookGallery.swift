import SwiftUI

/// All looks in small, three in a row. Many of them can be narrowed down, a few are seen at one glance anyway.
struct LookGallery: View {
    let state: AppearanceState
    let stills: Stills
    let browse: (Browsing) -> Void
    /// Shows one in large.
    let view: (Look) -> Void
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let looks = state.shown, part = state.browsing.part(of: looks)
        VStack(alignment: .leading, spacing: 12) {
            PageText(localized("Görünümler"), \.label).foregroundStyle(.soft).accessibilityAddTraits(.isHeader).padding(.horizontal, PageMetrics.inset)
            if Browsing.isLong(state.looks) {
                FilterRow(filters: LookFilter.useful(for: state.looks), chosen: state.browsing.filter) { filter in
                    browse(state.browsing.filtered(by: filter, among: state.looks))
                }
                .padding(.horizontal, -PageMetrics.margin)
                .padding(.bottom, 4)
            }
            // very large text needs the whole width, or its words break
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12, alignment: .top), count: textSize.isAccessibilitySize ? 1 : 3), spacing: 16) {
                ForEach(part) { look in
                    LookTile(look: look, still: Stills.Key(look: look.id, family: state.taste.family, scheme: state.scheme(of: look)), stills: stills, isViewed: look.id == state.viewed.id, isUsed: look.id == state.taste.look) { view(look) }
                }
            }
            if part.count < looks.count {
                PageGroup { ButtonRow(RowLabel(localized("\(looks.count) görünümün hepsini göster"))) { browse(state.browsing.opened()) } }
            }
        }
    }
}

/// One row of words to choose from, which runs on to the edges of the screen.
private struct FilterRow: View {
    let filters: [LookFilter]
    let chosen: LookFilter
    let choose: (LookFilter) -> Void
    @Environment(\.look) private var look

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 2) {
                ForEach(filters) { filter in
                    let isChosen = filter == chosen
                    Button { choose(filter) } label: {
                        Text(filter.name)
                            .typeset(isChosen ? \.label : \.detail)
                            .foregroundStyle(isChosen ? .ink : .soft)
                            .fixedSize()
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .frame(minHeight: 44)
                            .background { if isChosen { look.corners[\.chip].fill(.quiet) } }
                            .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                }
            }
            .padding(.horizontal, PageMetrics.margin)
        }
        .scrollIndicators(.hidden)
        // says that there is more at the side
        .mask {
            HStack(spacing: 0) {
                Rectangle()
                LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 40)
            }
        }
    }
}

/// A look in small. A touch shows it in large, and a check says that the app wears it.
private struct LookTile: View {
    let look: Look
    let still: Stills.Key
    let stills: Stills
    let isViewed: Bool
    let isUsed: Bool
    let view: () -> Void
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Button(action: view) {
            if textSize.isAccessibilitySize {
                HStack(spacing: 16) {
                    picture.frame(width: 110)
                    VStack(alignment: .leading, spacing: 2) {
                        PageText(look.name, \.body)
                        if isUsed { PageText(localized("Kullanılıyor"), \.detail).foregroundStyle(.soft) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(.rect)
            } else {
                VStack(spacing: 8) {
                    picture
                    Text(look.name).typeset(isUsed ? \.label : \.detail).foregroundStyle(isUsed || isViewed ? .ink : .soft).multilineTextAlignment(.center)
                }
                .contentShape(.rect)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(look.name)
        .accessibilityValue(isUsed ? localized("Kullanılıyor") : "")
        .accessibilityHint(localized("Yukarıda büyük gösterir"))
        .accessibilityAddTraits(isViewed ? .isSelected : [])
    }

    private var picture: some View {
        let shape = RoundedRectangle(cornerRadius: 16, style: .continuous)
        return StillPicture(look: look, key: still, stills: stills)
            .aspectRatio(Stills.size, contentMode: .fit)
            .clipShape(shape)
            .overlay { shape.strokeBorder(.line, lineWidth: 1) }
            .overlay(alignment: .bottomTrailing) { if isUsed { CheckBadge().padding(8) } }
    }
}

/// Says that this is the one in use, on a picture of any colour.
struct CheckBadge: View {
    var body: some View {
        Sign(.check)
            .typeset(\.label)
            .dynamicTypeSize(.large)
            .foregroundStyle(.onDeep)
            .frame(width: 28, height: 28)
            .background(.deep, in: .circle)
            .overlay { Circle().strokeBorder(.onDeep, lineWidth: 2) }
    }
}
