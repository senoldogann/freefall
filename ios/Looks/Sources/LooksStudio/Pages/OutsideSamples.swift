import Looks
import SwiftUI

/// The page "Dışarıda" in every state worth a look.
@MainActor
enum OutsideSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("outside", bar: .back) { page(.on, .open, .joined, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-off", bar: .back) { page(.off, .waitingForMac, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-replaced", bar: .back) { page(.off, .waitingForMac, .loginNeeded, isMacThere: true, nil, offBecause: .otherVPN) },
            PageSample("outside-stopped", bar: .back) { page(.off, .waitingForMac, .loginNeeded, isMacThere: false, nil, offBecause: .stopped) },
            PageSample("outside-refused", bar: .back) { page(.off, .waitingForMac, .loginNeeded, isMacThere: false, "iOS VPN iznini vermedi. Yeniden açıp İzin Ver'i seç.", offBecause: .hisChoice) },
            PageSample("outside-turning", bar: .back) { page(.turningOn, .waitingForMac, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-login", bar: .back) { page(.on, .opening, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-airplane", bar: .back) { page(.on, .shutOut, .joined, isMacThere: true, nil, offBecause: .hisChoice) },
            // everything is missing at once
            PageSample("outside-missing", bar: .back) { page(.on, .waitingForMac, .failed("Tailscale'in yönetim sayfasında bu telefonu onaylaman gerekiyor."), isMacThere: false, nil, offBecause: .hisChoice) },
        ]
    }

    private static func page(_ power: OutsideState.Power, _ door: OutsideState.Door, _ network: OutsideState.Network, isMacThere: Bool, _ problem: String?, offBecause: OutsideState.OffReason) -> OutsideScreen {
        OutsideScreen(state: OutsideState(power: power, offBecause: offBecause, door: door, network: network, isMacThere: isMacThere, hasOtherNetwork: isMacThere, problem: problem), actions: .none)
    }
}
