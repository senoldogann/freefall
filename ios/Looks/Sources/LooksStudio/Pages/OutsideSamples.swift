import Looks
import SwiftUI

/// The page "Dışarıda" in every state worth a look.
@MainActor
enum OutsideSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("outside", bar: .back) { page(.on, .open, .joined, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-off", bar: .back) { page(.off, .notPaired, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-replaced", bar: .back) { page(.off, .notPaired, .loginNeeded, isMacThere: true, nil, offBecause: .otherVPN) },
            PageSample("outside-stopped", bar: .back) { page(.off, .notPaired, .loginNeeded, isMacThere: false, nil, offBecause: .stopped) },
            PageSample("outside-refused", bar: .back) { page(.off, .notPaired, .loginNeeded, isMacThere: false, "iOS VPN iznini vermedi. Yeniden açıp İzin Ver'i seç.", offBecause: .hisChoice) },
            PageSample("outside-turning", bar: .back) { page(.turningOn, .notPaired, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-login", bar: .back) { page(.on, .opening, .loginNeeded, isMacThere: true, nil, offBecause: .hisChoice) },
            PageSample("outside-airplane", bar: .back) { page(.on, .shutOut, .joined, isMacThere: true, nil, offBecause: .hisChoice) },
            // everything is missing at once
            PageSample("outside-missing", bar: .back) { page(.on, .notPaired, .failed("Tailscale'in yönetim sayfasında bu telefonu onaylaman gerekiyor."), isMacThere: false, nil, offBecause: .hisChoice) },
            PageSample("outside-alone", bar: .back) { alone(.on, .open, .on) },
            PageSample("outside-alone-beginning", bar: .back) { alone(.on, .open, .beginning("Mac'in bunu henüz duymadı. Açılınca söylerim, o ana kadar planlarını yapabilir.")) },
            PageSample("outside-alone-incomplete", bar: .back) { alone(.on, .open, .incomplete("Mac'in öğrendikleri telefona geçmedi. Kapatıp yeniden aç.")) },
            PageSample("outside-alone-impossible", bar: .back) { alone(.on, .shutOut, .impossible("Önce telefonun kapısı açılmalı.")) },
            PageSample("outside-alone-shut", bar: .back) { alone(.off, .opening, .on) },
        ]
    }

    private static func page(_ power: OutsideState.Power, _ door: OutsideState.Door, _ network: OutsideState.Network, isMacThere: Bool, _ problem: String?, offBecause: OutsideState.OffReason) -> OutsideScreen {
        OutsideScreen(state: OutsideState(power: power, offBecause: offBecause, door: door, isPairedWithItself: door == .open, network: network, isMacThere: isMacThere, hasOtherNetwork: isMacThere, alone: .off, mind: nil, problem: problem), actions: .none)
    }

    private static func alone(_ power: OutsideState.Power, _ door: OutsideState.Door, _ alone: OutsideState.Alone) -> OutsideScreen {
        OutsideScreen(state: OutsideState(power: power, offBecause: .hisChoice, door: door, isPairedWithItself: door == .open, network: .joined, isMacThere: false, hasOtherNetwork: false, alone: alone, mind: "Sonnet 5.6", problem: nil), actions: .none)
    }
}
