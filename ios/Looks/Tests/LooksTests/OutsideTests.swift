@testable import Looks
import Testing

@Suite("Pages Dışarıda and Düğmelerle başlat")
struct OutsideTests {
    private func state(_ power: OutsideState.Power, _ door: OutsideState.Door, _ network: OutsideState.Network, isMacThere: Bool) -> OutsideState {
        OutsideState(power: power, offBecause: .hisChoice, door: door, network: network, isMacThere: isMacThere, hasOtherNetwork: false, problem: nil)
    }

    @Test("off by his own hand is calm, and off because another VPN came or iOS stopped it is not")
    func off() {
        let hero = { (reason: OutsideState.OffReason) in
            OutsideState(power: .off, offBecause: reason, door: .opening, network: .loginNeeded, isMacThere: true, hasOtherNetwork: true, problem: nil).hero
        }
        #expect(hero(.hisChoice).tone == .calm && hero(.otherVPN).tone == .urgent && hero(.stopped).tone == .urgent)
        #expect(Set([hero(.hisChoice), hero(.otherVPN), hero(.stopped)].map(\.title)).count == 3)
    }

    @Test("it is ready only when nothing is missing")
    func ready() {
        #expect(state(.on, .open, .joined, isMacThere: true).hero.title == "Dışarıda da hazırım")
        #expect(state(.on, .opening, .joined, isMacThere: true).hero.title == "Hazırlanıyor")
        #expect(state(.on, .failed("Wi-Fi’ye bağlan."), .joined, isMacThere: true).hero.tone == .urgent)
        #expect(state(.on, .open, .loginNeeded, isMacThere: true).hero.tone == .urgent)
        #expect(state(.on, .open, .joined, isMacThere: false).missing == ["Mac'ine bağlı değilim"])
        #expect(state(.on, .waitingForMac, .failed("x"), isMacThere: false).missing.count == 3)
    }

    @Test("the page Ayarlar promises to work outside only if the page Dışarıda does")
    func connection() {
        let outside = { (state: OutsideState) in Connection(state).outside }
        #expect(outside(state(.on, .open, .joined, isMacThere: true)) == .everywhere)
        // the door is open, but the private network was not joined: at home it works, outside nothing would
        #expect(outside(state(.on, .open, .loginNeeded, isMacThere: true)) == .incomplete)
        #expect(outside(state(.on, .open, .failed("x"), isMacThere: true)) == .incomplete)
        #expect(outside(state(.on, .open, .loginComing, isMacThere: true)) == .preparing)
        #expect(outside(state(.on, .opening, .joined, isMacThere: true)) == .preparing)
        #expect(outside(state(.on, .shutOut, .joined, isMacThere: true)) == .incomplete)
        #expect(outside(state(.on, .failed("Wi-Fi’ye bağlan."), .joined, isMacThere: true)) == .incomplete)
        // a Mac that sleeps is told above it
        #expect(outside(state(.on, .open, .joined, isMacThere: false)) == .everywhere)
        #expect(outside(state(.off, .open, .joined, isMacThere: true)) == .onlyAtHome)
    }

    @Test("every button is set up in three steps at most")
    func steps() { #expect(PhoneButton.allCases.allSatisfy { (1...3).contains($0.steps.count) }) }
}
