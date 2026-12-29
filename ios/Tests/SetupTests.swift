import Foundation
import Looks
import Testing

@testable import Freefall

/// What the page "Mac olmadan kur" is told, from what the tunnel says.
@Suite("Setting up without a Mac")
struct SetupTests {
    private func way(_ change: (inout Freefall.RouteWire.State) -> Void) -> Freefall.RouteWire.State {
        var state = Freefall.RouteWire.State()
        change(&state)
        return state
    }

    private func tunnel(isOn: Bool, _ state: Freefall.RouteWire.State, problem: String?) -> SetupState.Tunnel {
        SetupState.Tunnel(isOn: isOn, isTurningOn: false, state: state, pairing: PairingState(state), problem: problem)
    }

    @Test("a phone that is not paired with itself is led to that, and not told that its way is broken")
    func unpaired() {
        #expect(tunnel(isOn: false, way { _ in }, problem: nil) == .off)
        #expect(tunnel(isOn: false, way { _ in }, problem: "no") == .failed("no"))
        #expect(tunnel(isOn: true, way { _ in }, problem: "no") == .on)
        // a Mac may have let it in
        #expect(tunnel(isOn: true, way { $0.hasWay = true }, problem: nil) == .on)
    }

    @Test("after a restart on mobile data he is sent to the airplane mode, and on Wi-Fi he waits")
    func restarted() {
        #expect(tunnel(isOn: true, way { ($0.isPairedWithItself, $0.isShutOut) = (true, true) }, problem: "old") == .shutOut)
        #expect(tunnel(isOn: true, way { $0.isPairedWithItself = true }, problem: nil) == .starting)
        #expect(tunnel(isOn: true, way { ($0.isPairedWithItself, $0.isShutOut, $0.hasWay) = (true, true, true) }, problem: nil) == .on)
    }

    @Test("why the image is missing is said in words he can do something with", arguments: [
        (Freefall.RouteWire.Image.failed("the phone does not do it: DeviceLocked"), true), (.failed("noTicket(\"status 94\")"), false), (.failed("NSURLErrorDomain -1009"), false),
    ])
    func image(told: Freefall.RouteWire.Image, isLocked: Bool) {
        let shown = SetupState.ScreenImage(told)
        #expect((shown == .needsUnlock) == isLocked)
        if case let .failed(words) = shown { #expect(!words.contains("Domain") && !words.contains("status") && words.hasSuffix(".")) }
    }
}
