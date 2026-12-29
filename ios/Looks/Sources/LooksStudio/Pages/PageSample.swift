import Looks
import SwiftUI

/// One picture of a page: what is on it, and how one came there.
public struct PageSample {
    /// What iOS shows above a page.
    public enum Bar: Sendable {
        /// It lies over everything and has buttons of its own.
        case nothing
        /// The first page of a sheet, with "Bitti".
        case done
        /// A page behind it, with the way back.
        case back
        /// A page behind it that is saved.
        case backAndSave
        /// A page behind it to which something can be added.
        case backAndAdd
        /// A list behind it, before and while it is edited.
        case backAndEdit, backAndEditing
    }

    /// Becomes the name of the file: `<look>/pages/<name>-light.png`.
    public let name: String
    public let bar: Bar
    public let page: AnyView

    init(_ name: String, bar: Bar, @ViewBuilder page: () -> some View) {
        self.name = name
        self.bar = bar
        self.page = AnyView(page())
    }
}

/// Every page there are pictures of. A page keeps its samples in a file of its own next to this one.
@MainActor
public enum PageSamples {
    /// The first name is what `swift run LooksShots pages <name>` asks for.
    public static let all: [(name: String, samples: @MainActor (Taste) -> [PageSample])] = [
        ("kit", KitSamples.all(wearing:)),
        ("past", PastSamples.all(wearing:)),
        ("settings", SettingsSamples.all(wearing:)),
        ("appearance", AppearanceSamples.all(wearing:)),
        ("brain", BrainSamples.all(wearing:)),
        ("own-key", OwnKeySamples.all(wearing:)),
        ("trust", TrustSamples.all(wearing:)),
        ("voice", VoiceSamples.all(wearing:)),
        ("memory", MemorySamples.all(wearing:)),
        ("buttons", ButtonsSamples.all(wearing:)),
        ("outside", OutsideSamples.all(wearing:)),
        ("pairing", PairingSamples.all(wearing:)),
        ("setup", SetupSamples.all(wearing:)),
        ("vault", VaultSamples.all(wearing:)),
    ]
}
