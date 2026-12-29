import SwiftUI

/// Something to read.
public struct ValueRow: View {
    private let label: RowLabel

    public init(_ label: RowLabel) { self.label = label }

    public var body: some View {
        RowFrame { RowFace(label) } end: { EmptyView() }
            .accessibilityElement(children: .combine)
            .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// Leads to another page. Which one, the page says with `.navigationDestination(for:)`.
public struct LinkRow<Target: Hashable, Face: View>: View {
    private let target: Target
    private let hasSign: Bool
    private let face: Face

    /// With something of one's own in it.
    public init(to target: Target, @ViewBuilder face: () -> Face) {
        self.target = target
        hasSign = false
        self.face = face()
    }

    public var body: some View {
        Group {
            #if os(iOS)
            NavigationLink(value: target) { content }
            #else
            // without a stack around it, as in a picture, a link would be out of use
            Button {} label: { content }
            #endif
        }
        .buttonStyle(RowStyle())
        .containerValue(\.hasSign, hasSign)
    }

    private var content: some View {
        RowFrame { face } end: { Sign(.forward).typeset(\.detail).foregroundStyle(.soft) }
    }
}

public extension LinkRow where Face == RowFace {
    init(_ label: RowLabel, to target: Target) {
        self.target = target
        hasSign = label.glyph != nil
        face = RowFace(label)
    }
}

/// One of several of which one holds. What is chosen has a check.
public struct ChoiceRow: View {
    private let label: RowLabel
    private let isChosen: Bool
    private let choose: () -> Void

    public init(_ label: RowLabel, isChosen: Bool, choose: @escaping () -> Void) {
        self.label = label
        self.isChosen = isChosen
        self.choose = choose
    }

    public var body: some View {
        Button(action: choose) {
            RowFrame { RowFace(label) } end: { Sign(.check).foregroundStyle(.signalText).opacity(isChosen ? 1 : 0) }
        }
        .buttonStyle(RowStyle())
        .accessibilityAddTraits(isChosen ? .isSelected : [])
        .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// Something to do, in the colour of what can be tapped. With `RowLabel.action` it is a thing that something can be done about.
public struct ButtonRow: View {
    private let label: RowLabel
    private let action: () -> Void

    public init(_ label: RowLabel, action: @escaping () -> Void) {
        self.label = label
        self.action = action
    }

    public var body: some View {
        Button(action: action) { RowFrame { RowFace(label, tint: label.tone == .action ? nil : .signalText) } end: { EmptyView() } }
            .buttonStyle(RowStyle())
            .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// Something that takes away. Asking first is left to the app, with an alert.
public struct DangerRow: View {
    private let title: String
    private let action: () -> Void

    public init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    public var body: some View {
        Button(role: .destructive, action: action) { DangerFace(title: title) }
            .buttonStyle(RowStyle())
            .containerValue(\.hasSign, true)
    }
}

/// The same for something that is told and asked about on a page of its own first.
public struct DangerLink<Target: Hashable>: View {
    private let title: String
    private let target: Target

    public init(_ title: String, to target: Target) {
        self.title = title
        self.target = target
    }

    public var body: some View {
        Group {
            #if os(iOS)
            NavigationLink(value: target) { DangerFace(title: title) }
            #else
            Button {} label: { DangerFace(title: title) }
            #endif
        }
        .buttonStyle(RowStyle())
        .containerValue(\.hasSign, true)
    }
}

private struct DangerFace: View {
    let title: String

    var body: some View { RowFrame { RowFace(RowLabel(title).sign(.trash), tint: .danger) } end: { EmptyView() } }
}

/// One entry of a list that can be taken away with a swipe, with a long touch, or with the button that is there while the list
/// is being edited.
public struct RemovableRow: View {
    private let label: RowLabel
    private let isEditing: Bool
    private let remove: () -> Void

    public init(_ label: RowLabel, isEditing: Bool, remove: @escaping () -> Void) {
        self.label = label
        self.isEditing = isEditing
        self.remove = remove
    }

    public var body: some View {
        HStack(spacing: 0) {
            RowFrame { RowFace(label) } end: { EmptyView() }
                .accessibilityElement(children: .combine)
                .accessibilityAction(named: localized("Sil"), remove)
            if isEditing {
                Button(role: .destructive, action: remove) {
                    Sign(.trash)
                        .typeset(\.body)
                        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                        .foregroundStyle(.danger)
                        .frame(width: 56)
                        .frame(maxHeight: .infinity)
                        .frame(minHeight: PageMetrics.rowHeight)
                }
                .buttonStyle(RowStyle())
                .accessibilityLabel(localized("Sil: \(label.title)"))
                .transition(.opacity)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .contentShape(.rect)
        .contextMenu { deletion }
        #if os(iOS)
        .swipeActions { deletion }
        #endif
        .containerValue(\.hasSign, label.glyph != nil)
    }

    private var deletion: some View {
        Button(role: .destructive, action: remove) { Label { Text(localized("Sil")) } icon: { Sign(.trash) } }
    }
}

/// Something that is going on and takes a while.
public struct WaitingRow: View {
    private let label: RowLabel

    public init(_ label: RowLabel) { self.label = label }

    public var body: some View {
        RowFrame { RowFace(label) } end: {
            #if os(iOS)
            ProgressView()
            #else
            Circle().trim(from: 0.2, to: 1).stroke(.soft, lineWidth: 2.5).frame(width: 18, height: 18)
            #endif
        }
        .accessibilityElement(children: .combine)
        .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// The room of a row: its words, and at the end what shows what kind of row it is.
struct RowFrame<Face: View, End: View>: View {
    @ViewBuilder let face: Face
    @ViewBuilder let end: End

    var body: some View {
        HStack(spacing: PageMetrics.gap) {
            face.frame(maxWidth: .infinity, alignment: .leading)
            // stays small, so that the words keep the room
            end.typeset(\.body).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        }
        .padding(.horizontal, PageMetrics.inset)
        .padding(.vertical, 10)
        .frame(minHeight: PageMetrics.rowHeight)
    }
}

/// The whole row can be tapped and shows the finger on it.
struct RowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { Pressable(configuration: configuration) }

    private struct Pressable: View {
        let configuration: Configuration
        @Environment(\.isEnabled) private var isEnabled

        var body: some View {
            configuration.label
                .opacity(isEnabled ? 1 : 0.45)
                .background { if configuration.isPressed { Rectangle().fill(.ink.opacity(0.1)) } }
                .contentShape(.rect)
        }
    }
}
