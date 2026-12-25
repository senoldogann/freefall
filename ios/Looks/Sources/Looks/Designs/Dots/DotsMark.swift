import SwiftUI

/// What is going on, on the other side of the camera.
struct DotsMark: View {
    let flight: Flight

    var body: some View {
        if flight.phase == .working {
            DotsCircling(picture: DotsJewel.lit)
        } else {
            DotsField(picture: picture, margin: DotsField.closeMargin)
        }
    }

    private var picture: DotsPicture {
        switch flight.phase {
        case .idle, .working: DotsJewel.still
        case .listening: DotsJewel.voice
        case .asking: DotsJewel.question
        case .landed: DotsJewel.check
        case .failed: DotsJewel.cross
        }
    }
}
