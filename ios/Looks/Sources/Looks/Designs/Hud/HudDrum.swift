/// One digit of the altitude, on a drum that turns to the next one. As in every mechanical counter it turns only while the
/// digit behind it goes from 9 to 0.
struct HudDrum: Equatable {
    let digit: Int
    /// 0 shows the digit, 1 the next one.
    let turned: Double
    /// From the right end of the number to the middle of the digit, in points.
    let place: Double
    /// The thousands are larger, as in a real altimeter.
    let isLarge: Bool
    /// Whether a zero is left out, because no digit stands in front of it.
    let isLeading: Bool

    /// What can be seen of the drum, and by how many digits each is out of its place. The next one comes from above.
    var seen: [(digit: Int, shift: Double)] {
        let next = turned > 0 ? [((digit + 1) % 10, turned - 1)] : []
        return (isLeading && digit == 0 ? [] : [(digit, turned)]) + next
    }

    static func all(showing metres: Double) -> [HudDrum] {
        let value = max(metres, 0) / 10, tens = Int(value), rest = value.truncatingRemainder(dividingBy: 1)
        let turnsHundreds = tens % 10 == 9 ? rest : 0, turnsThousands = tens % 100 == 99 ? rest : 0
        return [
            HudDrum(digit: 0, turned: 0, place: 4.5, isLarge: false, isLeading: false),
            HudDrum(digit: tens % 10, turned: rest, place: 14, isLarge: false, isLeading: tens < 10),
            HudDrum(digit: tens / 10 % 10, turned: turnsHundreds, place: 23.5, isLarge: false, isLeading: tens < 100),
            HudDrum(digit: tens / 100, turned: turnsThousands, place: 34.6, isLarge: true, isLeading: true),
        ]
    }
}
