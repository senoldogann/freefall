import SwiftUI

/// The display where there is room for one sign only. While something is being done light falls through the arrow, and a
/// question fills all of it with red, because it waits for the owner.
struct DotsBadge: View {
    let flight: Flight

    var body: some View {
        Fitted { side in
            let picture = side < 40 ? small : large
            if flight.phase == .working && side >= 26 {
                DotsFalling(picture: picture)
            } else {
                DotsField(picture: picture, margin: flight.phase == .asking && side < 40 ? 0.8 : DotsField.closeMargin)
            }
        }
    }

    /// Next to it stands the mark, which tells what came of it.
    private var small: DotsPicture {
        switch flight.phase {
        case .idle, .landed, .failed: DotsJewel.still
        case .listening: DotsJewel.lit
        case .working: DotsJewel.arrow
        case .asking: DotsJewel.plate
        }
    }

    private var large: DotsPicture {
        switch flight.phase {
        case .idle: DotsJewel.fineStill
        case .listening: DotsJewel.fineLit
        case .working: DotsJewel.fineArrow
        case .asking: DotsJewel.finePlate
        case .landed: DotsJewel.fineCheck
        case .failed: DotsJewel.fineCross
        }
    }
}
