import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("Where a look says that its stage needs no clock, nothing on it uses one")
struct ClockTests {
    @Test("the time of a living screen is exact enough for a shader, which counts in 32 bits, even after a day")
    func exact() {
        #expect(Float(Clock.seconds(at: .now.addingTimeInterval(86_400))).ulp < 0.01)
    }

    /// It would stand still on the phone, and pictures do not show that, because they have a clock of their own.
    @Test(arguments: Look.all, [Phase.listening, .working, .asking])
    func rest(look: Look, phase: Phase) throws {
        // the arc of Altimetre is turned by iOS and not by this clock
        let isTurnedByIOS = look.id == Look.altimeter.id && phase == .working
        guard look.motion.stageRate.inPhase(phase) == nil, !isTurnedByIOS else { return }
        let (camera, size) = (try BackdropTests.camera.get(), CGSize(width: 300, height: 300))
        let picture = { (time: Double) in
            let stage = StagePicture(flight: Samples.flight(phase), level: 0).environment(\.frozenTime, time).frame(width: size.width, height: size.height)
            return try camera.photograph(stage.wearing(Taste(look: look.id, family: nil, size: .system)), size: size, scale: 1, isDark: look.scheme != .light).dataProvider?.data
        }
        // a slow machine now and then draws one a little differently; a clock would make every pair differ
        #expect(try (0..<3).contains { _ in try picture(0.3) == picture(7.9) })
    }
}
