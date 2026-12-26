import Looks
import SwiftUI

/// The page "Görünüm" and those behind it in every state worth a look. All names and texts are made up.
@MainActor
enum AppearanceSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("appearance", bar: .back) { OnPhone { AppearanceScreen(state: usual(taste, $0), actions: .none) } },
            PageSample("appearance-other", bar: .back) { OnPhone { AppearanceScreen(state: other(taste, $0), actions: .none) } },
            PageSample("appearance-full", bar: .back) { OnPhone { AppearanceScreen(state: full(taste, $0), actions: .none) } },
            PageSample("appearance-family", bar: .back) { FamilyScreen(taste: taste) { _ in } },
            PageSample("appearance-size", bar: .back) { SizeScreen(size: .system) { _ in } },
            PageSample("appearance-icon", bar: .back) {
                IconScreen(looks: Look.all, icon: IconState(current: taste.look, followsLook: true), choose: { _ in }, setFollowsLook: { _ in })
            },
        ]
    }

    private static func usual(_ taste: Taste, _ phone: ColorScheme) -> AppearanceState {
        AppearanceState(looks: Look.all, taste: taste, browsing: .start(at: taste.look), phoneScheme: phone, icon: IconState(current: taste.look, followsLook: false))
    }

    /// Another look than the one that is worn, on a phone whose icon cannot be changed.
    private static func other(_ taste: Taste, _ phone: ColorScheme) -> AppearanceState {
        let other = Look.all.last { $0.id != taste.look } ?? .altimeter
        let worn = Taste(look: taste.look, family: .grotesk, size: .medium)
        return AppearanceState(looks: Look.all, taste: worn, browsing: Browsing(viewed: other.id, filter: .all, isWhole: false), phoneScheme: phone, icon: nil)
    }

    /// 31 looks, all of them open, some with long names.
    private static func full(_ taste: Taste, _ phone: ColorScheme) -> AppearanceState {
        let names = ["Mermer Sessizlik", "Güneş Tutulması", "Başparmak Yayı", "Safir Mekanizma"]
        let more = (Look.all.count..<31).map { Look.all[$0 % Look.all.count].double(id: Look.ID(rawValue: "double\($0)"), name: names[$0 % names.count]) }
        return AppearanceState(
            looks: Look.all + more, taste: taste, browsing: Browsing(viewed: "double9", filter: .all, isWhole: true), phoneScheme: phone,
            icon: IconState(current: taste.look, followsLook: true)
        )
    }
}

/// Tells the page what the phone in the picture is, light or dark.
private struct OnPhone<Page: View>: View {
    @ViewBuilder let page: (ColorScheme) -> Page
    @Environment(\.colorScheme) private var scheme

    var body: some View { page(scheme) }
}
