public extension Look {
    /// Every look there is, in the order of the settings.
    static let all: [Look] = [
        .altimeter,
        .hud,
        .dots,
        .poster,
        .ink,
        .drop,
        .liquid,
        .ceramic,
        .obsidian,
        .editorial,
        .titanium,
        .sapphire,
        .prism,
        .mercury,
        .studio,
        .aurora,
        .orbit,
        .thumb,
        .strip,
        .glow,
        .tiles,
        .glacier,
        .vermilion,
        .kinetic,
        .lamp,
        .marble,
        .silk,
        .capsule,
        .eclipse,
        .sand,
        .hologram,
    ]

    /// The first six, then the material looks, then the icon-first ones.
    static let classics: [Look] = [.altimeter, .hud, .dots, .poster, .ink, .drop]
    static let materials: [Look] = [.liquid, .ceramic, .obsidian, .editorial, .titanium, .sapphire, .prism, .mercury, .studio, .aurora]
    static let icons: [Look] = [.orbit, .thumb, .strip, .glow, .tiles, .glacier, .vermilion, .kinetic, .lamp, .marble, .silk, .capsule, .eclipse, .sand, .hologram]
}
