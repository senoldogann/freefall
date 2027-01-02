import SwiftUI

/// The sheet in which the owner chooses who thinks, how much to think, how much to ask, and whether to work without the Mac.
public struct BrainSheet: View {
    private let state: BrainSheetState
    private let actions: BrainSheetActions

    public init(state: BrainSheetState, actions: BrainSheetActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        BrainSheetBody(state: state, actions: actions)
            .chatSized()
    }
}

private struct BrainSheetBody: View {
    let state: BrainSheetState
    let actions: BrainSheetActions
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.pixelLength) private var hair
    @Environment(\.chatScale) private var scale
    @Environment(\.isChatTall) private var isTall

    private static let railWidth: CGFloat = 56
    private static let railTileSize: CGFloat = 44

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                rail
                Rectangle()
                    .fill(.line)
                    .frame(width: hair)
                    .padding(.vertical, 8)
                    .accessibilityHidden(true)
                mainColumn
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            searchBar
        }
        .background { Rectangle().fill(.page).ignoresSafeArea() }
        #if os(iOS)
        .presentationDetents([.fraction(0.75), .large])
        .presentationDragIndicator(.visible)
        #endif
    }

    private var rail: some View {
        ScrollView {
            VStack(spacing: 6) {
                railButton(
                    isSelected: !state.isSearching && state.rail == .favorites,
                    isQuiet: false,
                    label: localized("Favoriler"),
                    action: { actions.selectRail(.favorites) }
                ) {
                    Sign(.star)
                        .font(.system(size: 19, weight: .semibold))
                        .lineHeight(nil)
                        .foregroundStyle(!state.isSearching && state.rail == .favorites ? .ink : .soft)
                }

                ForEach(state.providers) { provider in
                    let isSelected = !state.isSearching && state.rail == .provider(provider.id)
                    let isNeedsKey = provider.access == .needsKey
                    railButton(
                        isSelected: isSelected,
                        isQuiet: isNeedsKey,
                        label: isNeedsKey ? localized("\(provider.name), anahtar ekle") : provider.name,
                        action: {
                            if isNeedsKey {
                                actions.openKeySetup(provider.id)
                            } else {
                                actions.selectRail(.provider(provider.id))
                            }
                        }
                    ) {
                        ProviderMark(id: provider.id, name: provider.name, size: 24)
                            .foregroundStyle(.ink)
                            .overlay(alignment: .bottomTrailing) { if let tag = provider.tag { railTag(tag) } }
                            .opacity(isSelected ? 1 : (isNeedsKey ? 0.32 : 0.72))
                    }
                }
            }
            .frame(width: Self.railWidth)
            .padding(.top, 10)
            .padding(.bottom, 12)
        }
        .scrollIndicators(.hidden)
        .frame(width: Self.railWidth)
    }

    /// Stands over the corner of a mark that another one in the rail has as well.
    private func railTag(_ tag: String) -> some View {
        Text(verbatim: tag)
            .font(.system(size: 8, weight: .bold))
            .lineHeight(nil)
            .dynamicTypeSize(.large)
            .foregroundStyle(.ink)
            .padding(.horizontal, 3)
            .padding(.vertical, 1)
            .background(.page, in: .capsule)
            .overlay { Capsule().strokeBorder(.line, lineWidth: 0.75) }
            .fixedSize()
            .offset(x: 9, y: 5)
            .accessibilityHidden(true)
    }

    private func railButton<Icon: View>(
        isSelected: Bool,
        isQuiet: Bool,
        label: String,
        action: @escaping () -> Void,
        @ViewBuilder icon: () -> Icon
    ) -> some View {
        let shape = Plate(radius: min(look.corners.button, 12), style: look.corners.style, inset: 0)
        return Button(action: action) {
            icon()
                .frame(width: Self.railTileSize, height: Self.railTileSize)
                .background(isSelected ? AnyShapeStyle(.card) : AnyShapeStyle(.clear), in: shape)
                .overlay {
                    if isSelected, look.surface == .solid {
                        shape.strokeBorder(.line, lineWidth: 1)
                    }
                }
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityValue(isQuiet ? localized("Anahtar yok") : "")
    }

    private var mainColumn: some View {
        VStack(spacing: 0) {
            ZStack(alignment: .bottom) {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 2) {
                        if !state.isSearching {
                            sectionHeader
                        }
                        if let hold = state.hold {
                            Text(hold)
                                .chat(.rowLine)
                                .foregroundStyle(.warning)
                                .padding(.horizontal, 14)
                                .padding(.bottom, 8)
                        }
                        modelRows
                        if !state.isSearching, isTall {
                            optionsCard
                                .padding(.top, 12)
                        }
                    }
                    .padding(.top, 6)
                    .padding(.bottom, !state.isSearching && !isTall ? 20 : 12)
                }

                if !state.isSearching, !isTall {
                    LinearGradient(
                        colors: [colors.page.opacity(0), colors.page],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                    .frame(height: 18)
                    .allowsHitTesting(false)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            if !state.isSearching, !isTall {
                optionsCard
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    @ViewBuilder
    private var sectionHeader: some View {
        HStack(spacing: 6) {
            switch state.rail {
            case .favorites:
                Sign(.star)
                    .font(.system(size: 13 * scale, weight: .semibold))
                    .lineHeight(nil)
                    .foregroundStyle(.soft)
                Text(localized("Favoriler"))
                    .chat(.heading)
                    .foregroundStyle(.soft)
            case let .provider(id):
                if let provider = state.provider(id: id) {
                    ProviderMark(id: provider.id, name: provider.name, size: 15 * scale)
                        .foregroundStyle(.soft)
                    Text(provider.name)
                        .chat(.heading)
                        .foregroundStyle(.soft)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder
    private var modelRows: some View {
        if !state.isSearching, let provider = state.activeProvider, provider.access == .needsKey {
            needsKeyCard(provider)
        } else {
            let models = state.visibleModels
            if models.isEmpty {
                Text(emptyMessage)
                    .chat(.rowLine)
                    .foregroundStyle(.soft)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 16)
            } else {
                ForEach(models, id: \.key) { choice in
                    modelRow(choice)
                }
            }
        }
    }

    private var emptyMessage: String {
        if state.isSearching { return localized("Böyle bir model yok.") }
        if state.rail == .favorites { return localized("Henüz favori model yok.") }
        return state.activeProvider?.note ?? localized("Kullanılabilir model yok.")
    }

    private func needsKeyCard(_ provider: BrainProvider) -> some View {
        let shape = Plate(radius: min(look.corners.card, 16), style: look.corners.style, inset: 0)
        return VStack(alignment: .leading, spacing: 12) {
            Text(localized("\(provider.name) için henüz anahtar yok."))
                .chat(.modelTitle)
                .foregroundStyle(.ink)
            Text(localized("Anahtarını eklersen bu sağlayıcının modelleri burada görünür."))
                .chat(.rowLine)
                .foregroundStyle(.soft)
            Button { actions.openKeySetup(provider.id) } label: {
                HStack(spacing: 8) {
                    Sign(.key)
                        .chat(.heading)
                        .lineHeight(nil)
                    Text(localized("Anahtar ekle"))
                        .chat(.heading)
                }
                .foregroundStyle(.onDeep)
                .padding(.horizontal, 16)
                .frame(minHeight: 44)
                .background(.deep, in: Plate(radius: min(look.corners.button, 12), style: look.corners.style, inset: 0))
            }
            .buttonStyle(.plain)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.card, in: shape)
        .overlay { if look.surface == .solid { shape.strokeBorder(.line, lineWidth: 1) } }
        .padding(.horizontal, 10)
        .padding(.top, 4)
    }

    private func modelRow(_ choice: BrainChoice) -> some View {
        let isSelected = state.selected == choice.key
        let isFavorite = state.favorites.contains(choice.key)
        let rowShape = Plate(radius: min(look.corners.button, 12), style: look.corners.style, inset: 0)
        let providerName = state.provider(id: choice.providerID)?.name ?? choice.providerID
        let markSize = 20 * min(scale, 1.35)

        return HStack(spacing: 0) {
            Button { actions.selectModel(choice.key) } label: {
                HStack(spacing: 10) {
                    if state.showsProviderOnRows {
                        ProviderMark(id: choice.providerID, name: providerName, size: markSize)
                            .foregroundStyle(.ink)
                            .frame(width: max(20, markSize), alignment: .center)
                    }
                    VStack(alignment: .leading, spacing: 3) {
                        if isTall {
                            Text(choice.name)
                                .chat(isSelected ? .modelSelected : .modelTitle)
                                .foregroundStyle(.ink)
                                .lineLimit(3)
                                .truncationMode(.tail)
                            if choice.isRecommended {
                                recommendedBadge
                            }
                        } else {
                            HStack(alignment: .center, spacing: 6) {
                                Text(choice.name)
                                    .chat(isSelected ? .modelSelected : .modelTitle)
                                    .foregroundStyle(.ink)
                                    .lineLimit(2)
                                    .truncationMode(.tail)
                                if choice.isRecommended {
                                    recommendedBadge
                                }
                            }
                        }
                        if let note = choice.note, !note.isEmpty {
                            Text(note)
                                .chat(.rowTime)
                                .foregroundStyle(.soft)
                                .lineLimit(isTall ? 2 : 1)
                                .truncationMode(.tail)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.vertical, 6)

                    if isSelected {
                        Sign(.check)
                            .font(.system(size: 16 * min(scale, 1.25), weight: .semibold))
                            .lineHeight(nil)
                            .foregroundStyle(.ink)
                    }
                }
                .padding(.leading, 12)
                .padding(.trailing, 6)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .disabled(state.hold != nil)
            .accessibilityAddTraits(isSelected ? .isSelected : [])

            Button { actions.toggleFavorite(choice.key) } label: {
                Sign(isFavorite ? .star : .starOutline)
                    .font(.system(size: 17 * min(scale, 1.25), weight: .medium))
                    .lineHeight(nil)
                    .foregroundStyle(isFavorite ? AnyShapeStyle(.ink) : AnyShapeStyle(.soft.opacity(0.6)))
                    .frame(width: 44, height: 44)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isFavorite ? localized("Favorilerden çıkar: \(choice.name)") : localized("Favorilere ekle: \(choice.name)"))
        }
        .padding(.trailing, 2)
        .background(isSelected ? AnyShapeStyle(.card) : AnyShapeStyle(.clear), in: rowShape)
        .overlay {
            if isSelected, look.surface == .solid {
                rowShape.strokeBorder(.line, lineWidth: 1)
            }
        }
        .padding(.horizontal, 8)
    }

    private var recommendedBadge: some View {
        let badgeShape = Plate(radius: min(look.corners.chip, 6), style: look.corners.style, inset: 0)
        return Text(localized("Önerilen"))
            .chat(.badge)
            .lineHeight(nil)
            .foregroundStyle(.soft)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(.quiet, in: badgeShape)
            .fixedSize()
    }

    private var optionsCard: some View {
        let cardShape = Plate(radius: min(look.corners.card, 16), style: look.corners.style, inset: 0)
        return VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Text(localized("Seçenekler"))
                    .chat(.heading)
                    .foregroundStyle(.soft)
                if state.showsSelectedInOptionsHeader, let name = state.selectedChoice?.name {
                    Text(verbatim: "· \(name)")
                        .chat(.rowTime)
                        .foregroundStyle(.soft.opacity(0.8))
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
            }
            .padding(.leading, 6)
            .accessibilityAddTraits(.isHeader)

            VStack(spacing: 0) {
                if !state.availableEfforts.isEmpty {
                    effortRow.disabled(state.hold != nil)
                    optionDivider
                }
                trustRow
                optionDivider
                aloneRow
            }
            .background(.card, in: cardShape)
            .overlay { if look.surface == .solid { cardShape.strokeBorder(.line, lineWidth: 1) } }
        }
        .padding(.horizontal, 10)
        .padding(.bottom, 10)
    }

    private var effortRow: some View {
        let current = OwnKeyState.name(of: state.effectiveEffort)
        return optionMenuRow(title: localized("Düşünme düzeyi"), value: current, detail: nil) {
            ForEach(state.effortChoices, id: \.self) { level in
                Button { actions.setEffort(level) } label: {
                    if level == state.effectiveEffort {
                        Label { Text(OwnKeyState.name(of: level)) } icon: { Sign(.check) }
                    } else {
                        Text(OwnKeyState.name(of: level))
                    }
                }
            }
        }
    }

    private var trustRow: some View {
        let subtitle: String? = state.trust == .full ? state.fullTrustEnd : nil
        return optionMenuRow(title: localized("Ne kadar sorayım?"), value: state.trust.shortName, detail: subtitle) {
            ForEach(TrustMode.allCases) { mode in
                Button { actions.setTrust(mode) } label: {
                    if mode == state.trust {
                        Label { Text(mode.name) } icon: { Sign(.check) }
                    } else {
                        Text(mode.name)
                    }
                }
            }
            if state.trust == .full {
                Divider()
                Button(role: .destructive, action: actions.endFullTrust) {
                    Text(localized("Tam yetkiyi bitir"))
                }
            }
        }
    }

    @ViewBuilder
    private var aloneRow: some View {
        switch state.alone {
        case let .switchable(choice):
            let binding = Binding(
                get: { choice == .on },
                set: { actions.setAlone($0 ? .on : .off) }
            )
            HStack(spacing: 10) {
                Text(localized("Mac olmadan çalış"))
                    .chat(.option)
                    .foregroundStyle(.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                #if os(iOS)
                Toggle(isOn: binding) { EmptyView() }
                    .labelsHidden()
                    .tint(colors.deep)
                #else
                SheetDrawnSwitch(isOn: choice == .on)
                #endif
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(minHeight: 46)
            .contentShape(.rect)
            .onTapGesture { actions.setAlone(choice == .on ? .off : .on) }
            .accessibilityRepresentation {
                Toggle(localized("Mac olmadan çalış"), isOn: binding)
            }
        case let .locked(reason):
            VStack(alignment: .leading, spacing: 3) {
                Text(localized("Mac olmadan çalış"))
                    .chat(.option)
                    .foregroundStyle(.soft)
                Text(reason)
                    .chat(.rowTime)
                    .foregroundStyle(.soft)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .accessibilityElement(children: .combine)
        }
    }

    private func optionMenuRow<Items: View>(
        title: String,
        value: String,
        detail: String?,
        @ViewBuilder items: () -> Items
    ) -> some View {
        let face = optionRowFace(title: title, value: value, detail: detail)
        return Group {
            #if os(iOS)
            Menu { items() } label: { face }
            #else
            face
            #endif
        }
        .buttonStyle(RowStyle())
    }

    private func optionRowFace(title: String, value: String, detail: String?) -> some View {
        let layout = isTall
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4))
            : AnyLayout(HStackLayout(alignment: .center, spacing: 8))
        return layout {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .chat(.option)
                    .foregroundStyle(.ink)
                    .lineLimit(isTall ? 2 : 1)
                if let detail, !detail.isEmpty {
                    Text(detail)
                        .chat(.rowTime)
                        .foregroundStyle(.warning)
                        .lineLimit(isTall ? 2 : 1)
                }
            }
            if !isTall {
                Spacer(minLength: 4)
            }
            HStack(spacing: 5) {
                Text(value)
                    .chat(.optionValue)
                    .foregroundStyle(.soft)
                    .lineLimit(1)
                    .truncationMode(.tail)
                VStack(spacing: 2) {
                    Sign(.fold).font(.system(size: 8 * min(scale, 1.25), weight: .semibold)).lineHeight(nil)
                    Sign(.unfold).font(.system(size: 8 * min(scale, 1.25), weight: .semibold)).lineHeight(nil)
                }
                .foregroundStyle(.soft)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .contentShape(.rect)
    }

    private var optionDivider: some View {
        Rectangle()
            .fill(.line)
            .frame(height: hair)
            .padding(.leading, 14)
            .accessibilityHidden(true)
    }

    private var searchBar: some View {
        let query = Binding(
            get: { state.search },
            set: { actions.search($0) }
        )
        return HStack(spacing: 8) {
            Sign(.search)
                .font(.system(size: 15 * min(scale, 1.3), weight: .medium))
                .lineHeight(nil)
                .foregroundStyle(.soft)
            TextField(
                localized("Model ara"),
                text: query,
                prompt: Text(localized("Model ara")).foregroundStyle(.soft)
            )
            .textFieldStyle(.plain)
            .chat(.field)
            .environment(\.chatScale, min(scale, 1.35))
            .foregroundStyle(.ink)
            #if os(iOS)
            .submitLabel(.search)
            #endif
            if !state.search.isEmpty {
                Button { actions.search("") } label: {
                    Sign(.close)
                        .font(.system(size: 13 * min(scale, 1.3), weight: .semibold))
                        .lineHeight(nil)
                        .foregroundStyle(.soft)
                        .frame(width: 28, height: 28)
                        .contentShape(.circle)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(localized("Temizle"))
            }
        }
        .padding(.horizontal, 14)
        .frame(minHeight: 46)
        .surface(.field, in: .capsule)
        .padding(.horizontal, 16)
        .padding(.top, 4)
        .padding(.bottom, 10)
    }
}

#if os(macOS)
/// Stands for the switch of iOS in pictures; that of the Mac looks different.
private struct SheetDrawnSwitch: View {
    let isOn: Bool

    var body: some View {
        Capsule()
            .fill(isOn ? AnyShapeStyle(.deep) : AnyShapeStyle(.ink.opacity(0.18)))
            .frame(width: 51, height: 28)
            .overlay(alignment: isOn ? .trailing : .leading) {
                Circle().fill(.white).frame(width: 24, height: 24).padding(2)
            }
    }
}
#endif
