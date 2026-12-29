import SwiftUI

/// Something that is on or off. The whole row turns it.
public struct SwitchRow: View {
    private let label: RowLabel
    @Binding private var isOn: Bool
    @Environment(\.colors) private var colors
    @Environment(\.isEnabled) private var isEnabled

    public init(_ label: RowLabel, isOn: Binding<Bool>) {
        self.label = label
        _isOn = isOn
    }

    public var body: some View {
        // the words let a touch through to what lies behind them, so that the switch and the row never both turn it
        RowFrame { RowFace(label).allowsHitTesting(false) } end: {
            #if os(iOS)
            Toggle(isOn: $isOn) { EmptyView() }.labelsHidden().tint(colors.deep)
            #else
            DrawnSwitch(isOn: isOn)
            #endif
        }
        .opacity(isEnabled ? 1 : 0.45)
        .background { Color.clear.contentShape(.rect).onTapGesture { isOn.toggle() } }
        .accessibilityRepresentation { Toggle(isOn: $isOn) { RowFace(label) } }
        .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// One of a few, chosen in a menu. For something with a consequence use a `ChoiceRow` for each instead.
public struct PickRow<Option: Hashable>: View {
    private let label: RowLabel
    private let options: [Option]
    private let name: (Option) -> String
    @Binding private var choice: Option

    public init(_ label: RowLabel, options: [Option], choice: Binding<Option>, name: @escaping (Option) -> String) {
        self.label = label
        self.options = options
        self.name = name
        _choice = choice
    }

    public var body: some View {
        Group {
            #if os(iOS)
            Menu {
                Picker(label.title, selection: $choice) { ForEach(options, id: \.self) { Text(name($0)) } }
            } label: { content }
            #else
            content
            #endif
        }
        .buttonStyle(RowStyle())
        .containerValue(\.hasSign, label.glyph != nil)
    }

    private var content: some View {
        RowFrame { RowFace(label.value(name(choice))) } end: { Sign(.forward).rotationEffect(.degrees(90)).padding(.horizontal, 3).typeset(\.detail).foregroundStyle(.soft) }
    }
}

/// Something to write, as many lines as it takes.
public struct FieldRow: View {
    private let name: String
    @Binding private var text: String

    /// The name is shown while nothing is written.
    public init(_ name: String, text: Binding<String>) {
        self.name = name
        _text = text
    }

    public var body: some View {
        TextField(name, text: $text, prompt: Text(name).foregroundStyle(.soft), axis: .vertical).modifier(Writing())
    }
}

/// Something to write that stays letter by letter as it was written, such as a user name or an address.
public struct ExactRow: View {
    private let name: String
    @Binding private var text: String

    public init(_ name: String, text: Binding<String>) {
        self.name = name
        _text = text
    }

    public var body: some View {
        TextField(name, text: $text, prompt: Text(name).foregroundStyle(.soft))
            #if os(iOS)
            .textInputAutocapitalization(.never)
            #endif
            .autocorrectionDisabled()
            .modifier(Writing())
    }
}

/// Something to write that nobody may read over the owner's shoulder, such as a key.
public struct SecretRow: View {
    private let name: String
    @Binding private var text: String

    public init(_ name: String, text: Binding<String>) {
        self.name = name
        _text = text
    }

    public var body: some View {
        SecureField(name, text: $text, prompt: Text(name).foregroundStyle(.soft))
            #if os(iOS)
            .textInputAutocapitalization(.never)
            #endif
            .autocorrectionDisabled()
            .modifier(Writing())
    }
}

private struct Writing: ViewModifier {
    func body(content: Content) -> some View {
        content
            .textFieldStyle(.plain)
            .lineHeight(nil)
            .padding(.horizontal, PageMetrics.inset)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, minHeight: PageMetrics.rowHeight, alignment: .leading)
    }
}

#if os(macOS)
/// Stands for the switch of iOS in pictures; that of the Mac looks different.
private struct DrawnSwitch: View {
    let isOn: Bool

    var body: some View {
        Capsule()
            .fill(isOn ? AnyShapeStyle(.deep) : AnyShapeStyle(.ink.opacity(0.18)))
            .frame(width: 64, height: 28)
            .overlay(alignment: isOn ? .trailing : .leading) { Capsule().fill(.white).frame(width: 39, height: 24).padding(2) }
    }
}
#endif
