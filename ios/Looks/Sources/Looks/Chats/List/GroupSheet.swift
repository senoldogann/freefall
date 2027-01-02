import SwiftUI

/// The editable fields of a group of chats.
public struct GroupDraft: Equatable, Sendable {
    public var name: String
    public var glyph: Glyph
    public var tint: ChatGroup.Tint

    public init(name: String, glyph: Glyph, tint: ChatGroup.Tint) {
        self.name = name
        self.glyph = glyph
        self.tint = tint
    }

    public init(group: ChatGroup) {
        self.init(name: group.name, glyph: group.glyph, tint: group.tint)
    }

    public var trimmedName: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    public var canSave: Bool { !trimmedName.isEmpty }
}

/// Whether `GroupSheet` makes a new group or edits an existing one.
public enum GroupSheetMode: Hashable, Sendable {
    case create
    case edit
}

/// What the owner can do in `GroupSheet`.
@MainActor
public struct GroupSheetActions {
    public let save: (GroupDraft) -> Void
    public let cancel: () -> Void
    /// Takes the group apart while keeping its chats. Nil while creating a group.
    public let ungroup: (() -> Void)?

    public init(save: @escaping (GroupDraft) -> Void, cancel: @escaping () -> Void, ungroup: (() -> Void)?) {
        self.save = save
        self.cancel = cancel
        self.ungroup = ungroup
    }

    public static let none = GroupSheetActions(save: { _ in }, cancel: {}, ungroup: nil)
}

/// Sheet to name a group and pick its sign and colour.
public struct GroupSheet: View {
    @State private var draft: GroupDraft
    private let mode: GroupSheetMode
    private let actions: GroupSheetActions

    public init(draft: GroupDraft, mode: GroupSheetMode, actions: GroupSheetActions) {
        _draft = State(initialValue: draft)
        self.mode = mode
        self.actions = actions
    }

    public var body: some View {
        GroupSheetBody(draft: $draft, mode: mode, actions: actions)
            .chatSized()
    }
}

private struct GroupSheetBody: View {
    @Binding var draft: GroupDraft
    let mode: GroupSheetMode
    let actions: GroupSheetActions
    @Environment(\.colors) private var colors
    @Environment(\.look) private var look
    @Environment(\.chatScale) private var scale

    private static let tileSize: CGFloat = 44

    var body: some View {
        VStack(spacing: 0) {
            topBar
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    nameField
                    colorSection
                    glyphSection
                    if mode == .edit, let ungroup = actions.ungroup {
                        ungroupSection(ungroup)
                    }
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 32)
            }
        }
        .background { Rectangle().fill(.page).ignoresSafeArea() }
        #if os(iOS)
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        #endif
    }

    private var topBar: some View {
        HStack(spacing: 12) {
            Button(action: actions.cancel) {
                Text(localized("Vazgeç"))
                    .chat(.field)
                    .foregroundStyle(.soft)
                    .lineLimit(1)
                    .fixedSize()
                    .frame(minHeight: 44)
            }
            .buttonStyle(.plain)

            Spacer(minLength: 0)

            Text(mode == .create ? localized("Yeni grup") : localized("Grubu düzenle"))
                .chat(.sheetTitle)
                .foregroundStyle(.ink)
                .lineLimit(1)
                .minimumScaleFactor(0.85)

            Spacer(minLength: 0)

            Button {
                guard draft.canSave else { return }
                actions.save(GroupDraft(name: draft.trimmedName, glyph: draft.glyph, tint: draft.tint))
            } label: {
                Text(localized("Kaydet"))
                    .chat(.sheetTitle)
                    .foregroundStyle(draft.canSave ? AnyShapeStyle(.signalText) : AnyShapeStyle(.soft.opacity(0.45)))
                    .lineLimit(1)
                    .fixedSize()
                    .frame(minHeight: 44)
            }
            .buttonStyle(.plain)
            .disabled(!draft.canSave)
        }
        // bar buttons and title cap so Cancel / Title / Save stay on one line at largest sizes
        .environment(\.chatScale, min(scale, 1.15))
        .padding(.horizontal, 20)
        .padding(.top, 10)
        .padding(.bottom, 6)
    }

    private var nameField: some View {
        let shape = look.corners[\.button]
        return HStack(spacing: 12) {
            Sign(draft.glyph)
                .font(.system(size: 24 * min(scale, 1.3), weight: .medium))
                .lineHeight(nil)
                .foregroundStyle(draft.tint.color(in: colors))
                .frame(width: 32, height: 32)
            TextField(
                localized("Grup adı"),
                text: $draft.name,
                prompt: Text(localized("Grup adı")).foregroundStyle(.soft)
            )
            .textFieldStyle(.plain)
            .chat(.field)
            .foregroundStyle(.ink)
            .frame(minHeight: 48)
        }
        .padding(.horizontal, 14)
        .background(.card, in: shape)
        .overlay { if look.surface == .solid { shape.strokeBorder(.line, lineWidth: 1) } }
    }

    private var colorSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(localized("Renk"))
                .chat(.heading)
                .foregroundStyle(.soft)
                .accessibilityAddTraits(.isHeader)

            let columns = Array(repeating: GridItem(.flexible(), spacing: 4), count: 8)
            LazyVGrid(columns: columns, spacing: 8) {
                ForEach(ChatGroup.Tint.allCases, id: \.self) { tint in
                    let isChosen = draft.tint == tint
                    let swatchColor = tint.color(in: colors)
                    Button { draft.tint = tint } label: {
                        ZStack {
                            Circle()
                                .strokeBorder(isChosen ? swatchColor : .clear, lineWidth: 2)
                                .frame(width: 34, height: 34)
                            Circle()
                                .fill(swatchColor)
                                .frame(width: 24, height: 24)
                        }
                        .frame(width: Self.tileSize, height: Self.tileSize)
                        .contentShape(.circle)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(tint.name)
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                }
            }
            .padding(.vertical, 6)
            .padding(.horizontal, 6)
            .background(.card, in: look.corners[\.card])
            .overlay { if look.surface == .solid { look.corners[\.card].strokeBorder(.line, lineWidth: 1) } }
        }
    }

    private var glyphSection: some View {
        let tileShape = Plate(radius: min(look.corners.button, 12), style: look.corners.style, inset: 0)
        let selectedColor = draft.tint.color(in: colors)
        return VStack(alignment: .leading, spacing: 10) {
            Text(localized("Simge"))
                .chat(.heading)
                .foregroundStyle(.soft)
                .accessibilityAddTraits(.isHeader)

            let columns = [GridItem(.adaptive(minimum: Self.tileSize), spacing: 6)]
            LazyVGrid(columns: columns, spacing: 6) {
                ForEach(ChatGroup.glyphs, id: \.self) { glyph in
                    let isChosen = draft.glyph == glyph
                    Button { draft.glyph = glyph } label: {
                        Sign(glyph)
                            .font(.system(size: 20, weight: isChosen ? .semibold : .medium))
                            .lineHeight(nil)
                            .foregroundStyle(isChosen ? AnyShapeStyle(selectedColor) : AnyShapeStyle(.soft))
                            .frame(width: Self.tileSize, height: Self.tileSize)
                            .background(isChosen ? AnyShapeStyle(.quiet) : AnyShapeStyle(.clear), in: tileShape)
                            .overlay {
                                if isChosen {
                                    tileShape.strokeBorder(selectedColor.opacity(0.6), lineWidth: 1.5)
                                }
                            }
                            .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(glyph.rawValue)
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                }
            }
            .padding(10)
            .background(.card, in: look.corners[\.card])
            .overlay { if look.surface == .solid { look.corners[\.card].strokeBorder(.line, lineWidth: 1) } }
        }
    }

    private func ungroupSection(_ ungroup: @escaping () -> Void) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Button(role: .destructive, action: ungroup) {
                HStack(spacing: 10) {
                    Sign(.trash)
                        .chat(.option)
                        .lineHeight(nil)
                    Text(localized("Grubu dağıt"))
                        .chat(.option)
                }
                .foregroundStyle(.danger)
                .frame(maxWidth: .infinity, minHeight: 48)
                .background(.card, in: look.corners[\.card])
                .overlay { if look.surface == .solid { look.corners[\.card].strokeBorder(.line, lineWidth: 1) } }
            }
            .buttonStyle(.plain)

            Text(localized("Sohbetler silinmez, gruptan çıkar."))
                .chat(.rowLine)
                .foregroundStyle(.soft)
                .padding(.horizontal, 6)
        }
    }
}
