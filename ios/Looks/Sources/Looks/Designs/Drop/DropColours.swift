import SwiftUI

/// The water by day and by night. These colours are only drawn with, never written in.
struct DropColours {
    /// From the ceiling to the ground.
    let water: [Gradient.Stop]
    let heart: Color
    /// The other half when something is asked, from its top to its bottom.
    let warm: Color
    let ember: Color
    /// Light on the edge that faces the window, and the dark one across.
    let rim: Color
    let edge: Color
    let outline: Color
    let shadow: Color
    let caustic: Color
    let ring: Color

    init(scheme: ColorScheme) {
        let colour = { (hex: UInt32, opacity: Double) in Shade(hex, opacity: opacity).color }
        let stop = { (hex: UInt32, place: Double) in Gradient.Stop(color: colour(hex, 1), location: place) }
        if scheme == .dark {
            water = [stop(0x0B2C29, 0), stop(0x0E4A45, 0.16), stop(0x0F7A71, 0.5), stop(0x12958A, 0.8), stop(0x18A99C, 1)]
            heart = colour(0x7DF5DF, 0.75)
            warm = colour(0xFF9B7F, 1)
            ember = colour(0xE04E2C, 1)
            rim = colour(0xD9FFF7, 0.75)
            edge = colour(0x00231F, 0.8)
            outline = colour(0xA7F3E8, 0.22)
            shadow = colour(0x000000, 0.75)
            caustic = colour(0x4FDCCB, 0.75)
            ring = colour(0x4FDCCB, 1)
        } else {
            water = [stop(0xCFE7E3, 0), stop(0xA5D6CF, 0.16), stop(0x2FA197, 0.5), stop(0x118A80, 0.8), stop(0x0E8077, 1)]
            heart = colour(0x9DF3E3, 0.8)
            warm = colour(0xFF8767, 1)
            ember = colour(0xD8431F, 1)
            rim = colour(0xFFFFFF, 0.95)
            edge = colour(0x00443E, 0.55)
            outline = colour(0x0B5A53, 0.18)
            shadow = colour(0x0A3F3A, 0.4)
            caustic = colour(0xBFFFF3, 0.9)
            ring = colour(0x0E8077, 1)
        }
    }
}
