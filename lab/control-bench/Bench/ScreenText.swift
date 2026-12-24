import XCTest

/// One actionable or readable thing on screen, as the model sees it.
struct ScreenItem: Codable, Equatable {
    let index: Int
    let role: String
    let label: String
    let value: String
    let centerX: Int
    let centerY: Int
}

struct ScreenText: Codable, Equatable {
    let app: String
    let keyboardVisible: Bool
    let items: [ScreenItem]
}

private let roleNames: [XCUIElement.ElementType: String] = [
    .button: "button", .cell: "row", .staticText: "text", .textField: "field", .secureTextField: "secure",
    .searchField: "search", .textView: "field", .switch: "switch", .slider: "slider", .link: "link",
    .tab: "tab", .image: "image", .icon: "icon", .segmentedControl: "segment", .picker: "picker",
    .pickerWheel: "wheel", .datePicker: "date", .stepper: "stepper", .menuItem: "menu", .toggle: "switch",
]
private let containerRoles: Set<String> = ["row"]
private let passiveRoles: Set<String> = ["text", "image"]

private struct RawItem {
    let role: String
    let label: String
    let value: String
    let frame: CGRect
    /// False when the only name is a developer identifier such as "chevron".
    let hasSpokenName: Bool
}

/// Pure: drops what would cost tokens without adding a choice.
private func withoutNoise(_ items: [RawItem]) -> [RawItem] {
    items.enumerated().filter { offset, item in
        !items.enumerated().contains { other, candidate in
            guard other != offset else { return false }
            let isInside = candidate.frame.insetBy(dx: -2, dy: -2).contains(item.frame)
            let isNamelessPart = !item.hasSpokenName && candidate.hasSpokenName && isInside
            let isRowAroundItsButton = containerRoles.contains(item.role) && candidate.role != item.role
                && candidate.label == item.label && item.frame.contains(candidate.frame)
            let isRepeat = candidate.role == item.role && candidate.label == item.label
                && candidate.frame.intersects(item.frame) && other < offset
            return isNamelessPart || isRowAroundItsButton || isRepeat
        }
    }.map(\.element)
}

/// Pure: walks a snapshot and keeps only what is visible and useful to a decision.
func encodeScreen(app: String, root: any XCUIElementSnapshot, screen: CGRect) -> ScreenText {
    var keyboardVisible = false
    var raw: [RawItem] = []

    func visit(_ node: any XCUIElementSnapshot, insideControl: Bool) {
        if node.elementType == .keyboard {
            keyboardVisible = true
            return
        }
        let role = roleNames[node.elementType]
        let label = node.label.isEmpty ? node.identifier : node.label
        let value = (node.value as? String) ?? ""
        let visible = node.frame.width > 1 && node.frame.height > 1
            && screen.contains(CGPoint(x: node.frame.midX, y: node.frame.midY))
        let isPassive = role.map(passiveRoles.contains) ?? true
        let named = !label.isEmpty || !value.isEmpty
        let keep = visible && role != nil && named && !(insideControl && isPassive)
        if keep, let role {
            raw.append(RawItem(
                role: role, label: label, value: value == label ? "" : value, frame: node.frame,
                hasSpokenName: !node.label.isEmpty || !value.isEmpty
            ))
        }
        let childInsideControl = insideControl || (keep && !isPassive)
        for child in node.children { visit(child, insideControl: childInsideControl) }
    }
    visit(root, insideControl: false)

    let items = withoutNoise(raw).enumerated().map { offset, item in
        ScreenItem(
            index: offset + 1,
            role: item.role,
            label: String(item.label.replacingOccurrences(of: "\n", with: " ").prefix(80)),
            value: String(item.value.replacingOccurrences(of: "\n", with: " ").prefix(60)),
            centerX: Int(item.frame.midX),
            centerY: Int(item.frame.midY)
        )
    }
    return ScreenText(app: app, keyboardVisible: keyboardVisible, items: items)
}

/// The exact text that goes to the model, one line per item.
func render(_ screen: ScreenText) -> String {
    let lines = screen.items.map { item in
        "\(item.index) \(item.role) \"\(item.label)\"" + (item.value.isEmpty ? "" : " = \(item.value)")
    }
    return (["app \(screen.app)" + (screen.keyboardVisible ? ", keyboard up" : "")] + lines).joined(separator: "\n")
}
