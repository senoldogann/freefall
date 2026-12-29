import Testing
@testable import Looks

@Suite("Plans that the phone keeps")
struct PhonePlansTests {
    private let weather = PhonePlan(id: "1", task: "Hava", when: "Her gün 08.00"), reminders = PhonePlan(id: "2", task: "Anımsatıcılar", when: "Hafta içi 19.00")

    private func state(due: [DuePlan], plans: [PhonePlan], canTell: Bool) -> PhonePlansState {
        PhonePlansState(due: due, troubles: [], plans: plans, atTheMac: [], canTell: canTell)
    }

    @Test("one that can be started now stands there once, and can be taken away all the same")
    func once() {
        let state = state(due: [DuePlan(plan: weather, until: "08.30")], plans: [weather, reminders], canTell: true)
        #expect(state.listed(isEditing: false) == [reminders])
        #expect(state.listed(isEditing: true) == [weather, reminders])
    }

    @Test("nobody is promised to be told while iOS shows nothing")
    func silent() {
        #expect(state(due: [], plans: [weather], canTell: true).note.contains("haber veririm"))
        #expect(!state(due: [], plans: [weather], canTell: false).note.contains("haber"))
    }

    @Test("there is no plan only if none waits at the Mac either")
    func empty() {
        var state = state(due: [], plans: [], canTell: true)
        #expect(state.isEmpty)
        state.atTheMac = [ForLater(id: "1", title: "Hava", detail: nil)]
        #expect(!state.isEmpty)
    }
}
