import SwiftUI

/// The letters of the poster. In some places a part of them is larger or smaller than usual.
struct PosterType: Sendable {
    let name: String
    let style: TypeStyle

    static let usual = PosterType(name: "usual", sentence: .largeTitle, heading: Cut(.poster, .headline, .heavy), body: Cut(.poster, .body, .semibold))
    /// The buttons of the bar shout.
    static let bar = PosterType(name: "bar", sentence: .largeTitle, heading: Cut(.poster, .title2, .heavy).uppercased(), body: Cut(.poster, .body, .semibold))

    /// The more there is to read, the smaller it is set, as on any poster. What stands small below it is in letters of the usual width.
    static func fitting(_ text: String) -> PosterType {
        let heading = Cut(.poster, .headline, .heavy), body = Cut(.sanFrancisco, .body, .medium)
        return switch text.count {
        case ...70: PosterType(name: "short", sentence: .largeTitle, heading: heading, body: body)
        case ...130: PosterType(name: "long", sentence: .title, heading: heading, body: body)
        default: PosterType(name: "longer", sentence: .title2, heading: heading, body: body)
        }
    }

    private init(name: String, sentence: Font.TextStyle, heading: Cut, body: Cut) {
        self.name = name
        style = TypeStyle(
            wordmark: Cut(.poster, .title2, .heavy).uppercased(),
            state: Cut(.poster, .title3, .heavy),
            sentence: Cut(.poster, sentence, .heavy),
            question: Cut(.poster, .largeTitle, .heavy),
            place: Cut(.poster, .title2, .semibold),
            heading: heading,
            body: body,
            detail: Cut(.sanFrancisco, .subheadline, .medium),
            label: Cut(.poster, .subheadline, .heavy),
            number: Cut(.poster, .largeTitle, .heavy)
        )
    }
}
