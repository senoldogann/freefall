import CoreGraphics

/// What a thing on screen can be used for.
public enum Role: String, Codable, Sendable {
    case button, row, text, field, secure, search, toggle = "switch", slider, link, tab, image, icon
    case segment, picker, wheel, date, stepper, menu

    var isContainer: Bool { self == .row }
    var isPassive: Bool { self == .text || self == .image }
}

/// One node of the accessibility tree, free of XCTest types so this package can be tested on a Mac.
public struct Node: Sendable {
    public let role: Role?
    public let isKeyboard: Bool
    public let isSpinner: Bool
    public let label: String
    public let identifier: String
    public let value: String
    public let placeholder: String
    public let isSelected: Bool
    public let isEnabled: Bool
    public let frame: CGRect
    public let children: [Node]

    public init(
        role: Role?, isKeyboard: Bool, isSpinner: Bool, label: String, identifier: String, value: String, placeholder: String,
        isSelected: Bool, isEnabled: Bool, frame: CGRect, children: [Node]
    ) {
        self.role = role
        self.isKeyboard = isKeyboard
        self.isSpinner = isSpinner
        self.label = label
        self.identifier = identifier
        self.value = value
        self.placeholder = placeholder
        self.isSelected = isSelected
        self.isEnabled = isEnabled
        self.frame = frame
        self.children = children
    }
}

public struct Item: Codable, Equatable, Sendable {
    public let index: Int
    public let role: Role
    public let label: String
    public let value: String
    public let isSelected: Bool
    public let isEnabled: Bool
    public let center: CGPoint
}

public struct Screen: Equatable, Sendable {
    public let app: String
    /// What the keyboard's Return key says ("return", "Send", "Ara"), or nil when no keyboard is up.
    public let returnKey: String?
    /// A spinner is turning: the page is not finished.
    public let isLoading: Bool
    public let items: [Item]

    public var isKeyboardUp: Bool { returnKey != nil }

    public init(app: String, returnKey: String?, isLoading: Bool, items: [Item]) {
        self.app = app
        self.returnKey = returnKey
        self.isLoading = isLoading
        self.items = items
    }
}

private struct Candidate {
    let role: Role
    let label: String
    let value: String
    let isSelected: Bool
    let isEnabled: Bool
    let frame: CGRect
    /// False when the only name is a developer identifier such as "chevron".
    let hasSpokenName: Bool
}

private let longestLabel = 80
private let longestValue = 60

/// Keeps what is visible and useful for a decision. A real iOS page of about 170 nodes becomes 10 to 30 items.
public func encodeScreen(app: String, root: Node) -> Screen {
    var returnKey: String?
    var isLoading = false
    var found: [Candidate] = []

    func visit(_ node: Node, insideControl: Bool) {
        if node.isKeyboard {
            if root.frame.intersects(node.frame) { returnKey = returnKeyLabel(in: node) ?? "" }
            return
        }
        let value = node.value == node.placeholder ? "" : node.value
        let name = [node.label, node.placeholder, node.identifier].first { !$0.isEmpty } ?? ""
        let isVisible = node.frame.width > 1 && node.frame.height > 1
            && root.frame.contains(CGPoint(x: node.frame.midX, y: node.frame.midY))
        isLoading = isLoading || (node.isSpinner && isVisible)
        var isControl = insideControl
        if let role = node.role, isVisible, !(name.isEmpty && value.isEmpty), !(insideControl && role.isPassive) {
            found.append(Candidate(
                role: role, label: name, value: value == name ? "" : value,
                isSelected: node.isSelected, isEnabled: node.isEnabled, frame: node.frame,
                hasSpokenName: !node.label.isEmpty || !node.placeholder.isEmpty || !value.isEmpty
            ))
            isControl = isControl || !role.isPassive
        }
        for child in node.children { visit(child, insideControl: isControl) }
    }
    visit(root, insideControl: false)

    let items = withoutNoise(found).enumerated().map { offset, candidate in
        Item(
            index: offset + 1,
            role: candidate.role,
            label: oneLine(candidate.label, limit: longestLabel),
            value: oneLine(candidate.value, limit: longestValue),
            isSelected: candidate.isSelected,
            isEnabled: candidate.isEnabled,
            center: CGPoint(x: candidate.frame.midX.rounded(), y: candidate.frame.midY.rounded())
        )
    }
    return Screen(app: app, returnKey: returnKey, isLoading: isLoading, items: items)
}

private func returnKeyLabel(in node: Node) -> String? {
    if node.identifier.lowercased() == "return" { return node.label }
    return node.children.lazy.compactMap(returnKeyLabel).first
}

private func withoutNoise(_ candidates: [Candidate]) -> [Candidate] {
    candidates.enumerated().filter { offset, item in
        if item.role.isContainer, !item.hasSpokenName { return false }
        return !candidates.enumerated().contains { other, candidate in
            guard other != offset else { return false }
            let sharesRow = candidate.frame.minY <= item.frame.midY && item.frame.midY <= candidate.frame.maxY
            let isNamelessPart = !item.hasSpokenName && candidate.hasSpokenName && !candidate.role.isPassive && sharesRow
            let isRowAroundItsButton = item.role.isContainer && candidate.role != item.role
                && candidate.label == item.label && item.frame.contains(candidate.frame)
            let isRepeat = other < offset && candidate.role == item.role && candidate.label == item.label
                && candidate.frame.intersects(item.frame)
            return isNamelessPart || isRowAroundItsButton || isRepeat
        }
    }.map(\.element)
}

private func oneLine(_ text: String, limit: Int) -> String {
    String(text.split(whereSeparator: \.isNewline).joined(separator: " ").prefix(limit))
}

/// The exact text the model reads.
public func render(_ screen: Screen) -> String {
    let header = "app \"\(screen.app)\"" + (screen.returnKey.map { ", keyboard up, enter means \"\($0)\"" } ?? "")
        + (screen.isLoading ? ", still loading" : "") + (screen.items.isEmpty ? ", nothing readable" : "")
    let lines = screen.items.map { item in
        "\(item.index) \(item.role.rawValue) \"\(item.label)\"" + (item.value.isEmpty ? "" : " = \(item.value)")
            + (item.isSelected ? ", selected" : "") + (item.isEnabled ? "" : ", disabled")
    }
    return ([header] + lines).joined(separator: "\n")
}

/// Finds the same thing on a newer reading of the screen, because pages move while the model thinks.
public func relocate(_ item: Item, on screen: Screen) -> Item? {
    screen.items
        .filter { $0.role == item.role && $0.label == item.label }
        .min { distance($0.center, item.center) < distance($1.center, item.center) }
}

private func distance(_ a: CGPoint, _ b: CGPoint) -> CGFloat { hypot(a.x - b.x, a.y - b.y) }
