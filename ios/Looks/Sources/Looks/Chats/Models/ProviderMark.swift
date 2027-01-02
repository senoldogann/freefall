import SwiftUI

/// The mark of an AI provider, in its own colours if it has some, or a clean two-letter tile for one without a mark here.
public struct ProviderMark: View {
    public enum Kind: Equatable, Sendable {
        case asset(String)
        case monogram(String)
    }

    private let id: String
    private let name: String
    private let size: CGFloat
    @Environment(\.look) private var look

    public init(id: String, name: String, size: CGFloat) {
        self.id = id
        self.name = name
        self.size = size
    }

    public nonisolated static func kind(for id: String, name: String) -> Kind {
        switch id.lowercased() {
        // as the Mac calls them (`Provider` in mac/src/core/provider.rs): the plan and the key are the same Claude
        case "claude_plan", "claude_key": .asset("mark.claude")
        case "gemini": .asset("mark.gemini")
        case "openrouter": .asset("mark.openrouter")
        case "ollama": .asset("mark.ollama")
        case "openai": .asset("mark.openai")
        case "xai": .asset("mark.xai")
        default: .monogram(Self.initials(of: name))
        }
    }

    private nonisolated static func initials(of name: String) -> String {
        let letters = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !letters.isEmpty else { return "AI" }
        let words = letters.split(whereSeparator: \.isWhitespace)
        if words.count >= 2, let first = words[0].first, let second = words[1].first {
            return String([first, second]).uppercased()
        }
        return String(letters.prefix(2)).uppercased()
    }

    public var body: some View {
        switch Self.kind(for: id, name: name) {
        case let .asset(assetName):
            // the catalog says of each whether it has colours of its own or takes that of the text
            Image(assetName, bundle: .module)
                .resizable()
                .scaledToFit()
                .frame(width: size, height: size)
                .accessibilityHidden(true)
        case let .monogram(letters):
            let tile = Plate(radius: size * 0.25, style: look.corners.style, inset: 0)
            Text(verbatim: letters)
                .font(.system(size: max(size * 0.44, 8), weight: .bold, design: .rounded))
                .lineHeight(nil)
                .dynamicTypeSize(.large)
                .minimumScaleFactor(0.7)
                .lineLimit(1)
                .frame(width: size, height: size)
                .background(.ink.opacity(0.11), in: tile)
                .overlay { tile.strokeBorder(.line, lineWidth: 0.75) }
                .accessibilityHidden(true)
        }
    }
}
