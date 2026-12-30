@testable import Looks
import Testing

@Suite("Pages Dışarıda and Düğmelerle başlat")
struct OutsideTests {
    private func state(_ power: OutsideState.Power, _ door: OutsideState.Door, _ network: OutsideState.Network, isMacThere: Bool) -> OutsideState {
        OutsideState(power: power, offBecause: .hisChoice, door: door, isPairedWithItself: false, network: network, isMacThere: isMacThere, hasOtherNetwork: false, alone: .off, mind: nil, problem: nil)
    }

    @Test("off by his own hand is calm, and off because another VPN came or iOS stopped it is not")
    func off() {
        let hero = { (reason: OutsideState.OffReason) in
            OutsideState(power: .off, offBecause: reason, door: .opening, isPairedWithItself: false, network: .loginNeeded, isMacThere: true, hasOtherNetwork: true, alone: .off, mind: nil, problem: nil).hero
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
        #expect(state(.on, .notPaired, .failed("x"), isMacThere: false).missing.count == 3)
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

    @Test("a build without the tunnel does not lead to the page about it, nor tell him to go there")
    func withoutTunnel() {
        let without = Connection(OutsideState(power: .off, offBecause: .notInThisApp, door: .opening, isPairedWithItself: false, network: .loginNeeded, isMacThere: true, hasOtherNetwork: false, alone: .off, mind: nil, problem: nil))
        #expect(without.row == nil && without.advice == nil && without.outside == .onlyAtHome)
        let with = Connection(state(.off, .opening, .loginNeeded, isMacThere: true))
        #expect(with.row != nil)
    }

    @Test("whoever wants no Mac misses none, and no private network that leads to it")
    func alone() {
        var alone = state(.on, .open, .loginNeeded, isMacThere: false)
        #expect(Connection(alone).title == "Mac'ine bağlı değil" && !Connection(alone).isWell)
        alone.alone = .on
        #expect(alone.missing == ["Düşünmem için anahtar yok"] && !Connection(alone).isWell)
        alone.mind = "Sonnet 5.6"
        #expect(alone.missing.isEmpty && alone.hero.tone == .calm)
        #expect(Connection(alone).isWell && Connection(alone).advice == nil)
        // without its own hands it can do nothing, and says so
        for power in [OutsideState.Power.on, .off] {
            var shut = state(power, .shutOut, .joined, isMacThere: false)
            (shut.alone, shut.mind) = (.on, "Sonnet 5.6")
            #expect(shut.hero.tone == .urgent && !Connection(shut).isWell)
        }
        alone.alone = .incomplete("Bir şey eksik.")
        #expect(alone.isAlone && alone.canChangeAlone && alone.aloneNote == "Bir şey eksik." && alone.hero.tone == .calm)
        alone.alone = .kept("Bir iş yapıyorum.")
        #expect(alone.isAlone && !alone.canChangeAlone && alone.aloneNote != nil)
        alone.alone = .impossible("Önce kapı açılmalı.")
        #expect(!alone.canChangeAlone && !alone.isAlone && alone.aloneNote != nil)
    }

    @Test("every button is set up in three steps at most")
    func steps() { #expect(PhoneButton.allCases.allSatisfy { (1...3).contains($0.steps.count) }) }
}
