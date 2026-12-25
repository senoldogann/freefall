import Testing
@testable import Reflex

/// What an app does that iOS does not let go, looking every 100 ms: when, and what.
private func visit(readyAfter: Int?, macAfter: Int?) -> [String] {
    var tried: Int?
    var steps: [String] = []
    for time in stride(from: 0, through: 7_000, by: 100) {
        let step = Visit.step(
            after: .milliseconds(time),
            isReady: readyAfter.map { time >= $0 } ?? false,
            hasMac: macAfter.map { time >= $0 } ?? false,
            sinceTried: tried.map { .milliseconds(time - $0) }
        )
        if step == .stay { continue }
        tried = time
        steps.append("\(time) \(step)")
    }
    return steps
}

@Test func theMacIsAskedAsSoonAsTheMicrophoneIsOpen() {
    // it may not have heard, so it is asked again, but not without end
    let steps = visit(readyAfter: 400, macAfter: 0)
    #expect(steps.prefix(5) == ["400 askMac", "1100 askMac", "1800 askMac", "2500 askMac", "3200 goHome"])
}

@Test func aMacThatComesLateIsStillAsked() {
    #expect(visit(readyAfter: 400, macAfter: 1_700).first == "1700 askMac")
    // without one the app leaves by itself
    #expect(visit(readyAfter: 400, macAfter: nil).first == "3000 goHome")
}

@Test func nothingKeepsTheAppInFrontForSevenSeconds() {
    // the microphone did not open and the owner reads why; and if iOS does not follow, the app tries again
    #expect(visit(readyAfter: nil, macAfter: 0) == ["6000 goHome", "6700 goHome"])
    #expect(visit(readyAfter: nil, macAfter: nil) == ["6000 goHome", "6700 goHome"])
    #expect(visit(readyAfter: 5_000, macAfter: 0).first == "5000 goHome")
}

@Test func onlyAnAppThatTheButtonOpenedLeavesAgain() {
    #expect(Visit.isOpened(inFrontFor: nil))
    #expect(Visit.isOpened(inFrontFor: .milliseconds(300)))
    #expect(!Visit.isOpened(inFrontFor: .seconds(20)))
}

@Test func onePressCountsOnce() {
    #expect(Visit.isSamePress(after: .milliseconds(80)))
    #expect(!Visit.isSamePress(after: .seconds(2)))
}
