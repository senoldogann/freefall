import SwiftUI

/// The pages behind "Görünüm".
public enum AppearancePlace: Hashable, Sendable {
    case family, size, icon
}

/// All that the page "Görünüm" and those behind it show, as a plain value.
public struct AppearanceState: Equatable {
    /// Every look there is to choose from, in the order of the gallery.
    public var looks: [Look]
    /// What the app wears.
    public var taste: Taste
    /// What the owner is looking at, which changes nothing yet.
    public var browsing: Browsing
    /// Whether the phone is light or dark. The page cannot tell by itself: a look may exist only in one of them.
    public var phoneScheme: ColorScheme
    /// Nil where iOS cannot change the icon.
    public var icon: IconState?

    public init(looks: [Look], taste: Taste, browsing: Browsing, phoneScheme: ColorScheme, icon: IconState?) {
        self.looks = looks
        self.taste = taste
        self.browsing = browsing
        self.phoneScheme = phoneScheme
        self.icon = icon
    }

    /// Those that the filter lets through.
    var shown: [Look] { looks.filter(browsing.filter.fits) }

    /// The one in the large preview.
    var viewed: Look { shown.first { $0.id == browsing.viewed } ?? shown.first ?? .altimeter }

    /// Light or dark, as a picture of this look has to be here: the one that is asked for, or else that of the phone.
    func scheme(of look: Look) -> ColorScheme { look.scheme ?? browsing.filter.scheme ?? phoneScheme }
}

/// Where the owner is in the gallery.
public struct Browsing: Equatable, Sendable {
    public let viewed: Look.ID
    public let filter: LookFilter
    /// Whether a long gallery is there in full.
    public let isWhole: Bool

    public init(viewed: Look.ID, filter: LookFilter, isWhole: Bool) {
        self.viewed = viewed
        self.filter = filter
        self.isWhole = isWhole
    }

    /// How it begins: with the look that is worn.
    public static func start(at look: Look.ID) -> Browsing { Browsing(viewed: look, filter: .all, isWhole: false) }

    func viewing(_ look: Look.ID) -> Browsing { Browsing(viewed: look, filter: filter, isWhole: isWhole) }
    func opened() -> Browsing { Browsing(viewed: viewed, filter: filter, isWhole: true) }

    /// Stays with the same look if the filter lets it through, and goes to the first one otherwise.
    func filtered(by filter: LookFilter, among looks: [Look]) -> Browsing {
        let left = looks.filter(filter.fits).map(\.id)
        return Browsing(viewed: left.contains(viewed) ? viewed : left.first ?? viewed, filter: filter, isWhole: isWhole)
    }

    /// The first rows of a long gallery, so that what stands below it is not far away.
    func part(of looks: [Look]) -> [Look] { isWhole || !Self.isLong(looks) ? looks : Array(looks.prefix(Self.first)) }

    /// Too many to be seen at one glance.
    static func isLong(_ looks: [Look]) -> Bool { looks.count > most }

    private static let most = 12
    private static let first = 9
}

/// What the gallery can be narrowed down to. All of it is read from the values of a look, so a new one needs to say nothing.
public enum LookFilter: String, CaseIterable, Hashable, Identifiable, Sendable {
    case all, light, dark, glass, matte, round, angular

    public var id: Self { self }

    var name: String {
        switch self {
        case .all: "Tümü"
        case .light: "Açık"
        case .dark: "Koyu"
        case .glass: "Cam"
        case .matte: "Mat"
        case .round: "Yuvarlak"
        case .angular: "Köşeli"
        }
    }

    func fits(_ look: Look) -> Bool {
        switch self {
        case .all: true
        case .light: look.scheme != .dark
        case .dark: look.scheme != .light
        case .glass: look.surface != .solid
        case .matte: look.surface == .solid
        case .round: !look.corners.areAngular
        case .angular: look.corners.areAngular
        }
    }

    /// Most looks can be both; whoever asks for one wants to see that.
    var scheme: ColorScheme? {
        switch self {
        case .light: .light
        case .dark: .dark
        case .all, .glass, .matte, .round, .angular: nil
        }
    }

    /// Without those that would show nothing or leave nothing out. Light and dark always change the pictures.
    static func useful(for looks: [Look]) -> [LookFilter] {
        allCases.filter { filter in
            let count = looks.count(where: filter.fits)
            return filter == .all || (count > 0 && (count < looks.count || filter.scheme != nil))
        }
    }
}

private extension Corners {
    var areAngular: Bool { style == .cut || card < 16 }
}

/// Which icon is on the home screen.
public struct IconState: Equatable, Sendable {
    public var current: Look.ID
    /// Whether it changes together with the look.
    public var followsLook: Bool

    public init(current: Look.ID, followsLook: Bool) {
        self.current = current
        self.followsLook = followsLook
    }
}

/// What the owner can do on the page "Görünüm" and those behind it.
@MainActor
public struct AppearanceActions {
    /// He looks at something else. Only the page changes.
    public let browse: (Browsing) -> Void
    /// The app puts this look on.
    public let use: (Look) -> Void
    public let setFamily: (Family?) -> Void
    public let setSize: (TextSize) -> Void
    /// An icon of its own, whatever the look is.
    public let setIcon: (Look) -> Void
    public let setIconFollowsLook: (Bool) -> Void

    public init(
        browse: @escaping (Browsing) -> Void, use: @escaping (Look) -> Void, setFamily: @escaping (Family?) -> Void, setSize: @escaping (TextSize) -> Void,
        setIcon: @escaping (Look) -> Void, setIconFollowsLook: @escaping (Bool) -> Void
    ) {
        self.browse = browse
        self.use = use
        self.setFamily = setFamily
        self.setSize = setSize
        self.setIcon = setIcon
        self.setIconFollowsLook = setIconFollowsLook
    }

    /// For a picture, which nobody can press.
    public static let none = AppearanceActions(browse: { _ in }, use: { _ in }, setFamily: { _ in }, setSize: { _ in }, setIcon: { _ in }, setIconFollowsLook: { _ in })
}

public extension Look {
    /// What the icon of this look is called in the app. Nil stands for the one the app comes with.
    var iconName: String? { self == .altimeter ? nil : "Icon-\(id.rawValue)" }

    /// A picture of it, because iOS does not hand out the icon itself.
    internal var iconPicture: Image { Image(decorative: "icon.\(id.rawValue)", bundle: .module) }
}

extension Look {
    /// The same look under another name, to try the gallery with more of them than there are.
    package func double(id: ID, name: String) -> Look {
        Look(id: id, name: name, motto: motto, palette: palette, type: type, corners: corners, motion: motion, glyphs: glyphs, surface: surface, titleBar: titleBar, scheme: scheme, drawing: drawing)
    }
}
