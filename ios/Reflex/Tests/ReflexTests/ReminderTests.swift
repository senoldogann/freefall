import Testing
@testable import Reflex

@Test("he is asked once more after twenty seconds, later if the question was long, and never when there is no time left to answer", arguments: [
    (0, 20), (12, 20), (15, 23), (27, 35), (28, nil), (45, nil),
] as [(Int, Int?)])
func reminder(spoken: Int, due: Int?) {
    #expect(Reminder.due(spoken: .seconds(spoken)) == due.map { .seconds($0) })
}
