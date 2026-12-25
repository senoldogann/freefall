import SwiftUI

/// The drop at one moment.
struct InkDropPicture: View {
    let soak: InkSoak
    let paper: InkPaper
    @Environment(\.colors) private var colors

    var body: some View { Printed(picture: soak.print(on: paper).picture(in: InkTones(colors))) }
}

/// The ring at one moment.
struct InkRingPicture: View {
    let round: InkRound
    let ring: InkRing
    @Environment(\.colors) private var colors

    var body: some View { Printed(picture: round.print(on: ring).picture(in: InkTones(colors))) }
}

private struct Printed: View {
    let picture: CGImage?

    var body: some View { if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).aspectRatio(1, contentMode: .fit) } }
}
