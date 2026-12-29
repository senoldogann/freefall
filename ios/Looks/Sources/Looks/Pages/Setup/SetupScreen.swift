import SwiftUI

/// The page "Mac olmadan kur": what is ready, what is missing, and the one next step to run Freefall on this iPhone alone.
public struct SetupScreen: View {
    private let state: SetupState
    private let actions: SetupActions

    public init(state: SetupState, actions: SetupActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        let hero = state.hero
        PageScreen(localized("Mac olmadan kur")) {
            PageGroup {
                HeroRow(hero.glyph, title: hero.title, detail: hero.detail, tone: hero.tone)
            }
            if let action = state.action {
                MainButton(action.title) { perform(action.kind) }
            }
            if let steps = state.airplaneSteps {
                PageGroup(localized("Şimdi")) {
                    StepList(steps).padding(.top, 10).padding(.bottom, 2)
                }
            }
            PageGroup(localized("Adımlar")) {
                ForEach(state.rows) { row in
                    let label = RowLabel(row.title).sign(row.glyph).value(row.value)
                    switch row.kind {
                    case .done: DoneRow(label)
                    case .waiting: WaitingRow(label)
                    case .pending: ValueRow(label)
                    }
                }
            }
        }
    }

    private func perform(_ kind: SetupState.ActionKind) {
        switch kind {
        case .turnOnTunnel: actions.turnOnTunnel()
        case .openPairing: actions.openPairing()
        case .loadImage: actions.loadImage()
        case .openOwnKey: actions.openOwnKey()
        }
    }
}
