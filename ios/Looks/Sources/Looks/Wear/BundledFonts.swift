#if os(iOS)
import CoreText
import Foundation
import Synchronization

/// Makes a bundled family known to the app when it is first worn.
///
/// The widgets list all files in `UIAppFonts`, because iOS draws them in a process that knows no others. In the app that
/// would cost every start about a millisecond for each of the 28 files, mostly for letters nobody sees (measured
/// 2026-12-25 on the Mac: 32 ms for all, 8 ms for one family).
enum BundledFonts {
    private static let known = Mutex<Set<Family>>([])
    private static let isListed = Bundle.main.object(forInfoDictionaryKey: "UIAppFonts") != nil

    static func prepare(_ family: Family) {
        guard !isListed else { return }
        known.withLock { known in
            guard known.insert(family).inserted else { return }
            for file in family.files {
                guard let url = Bundle.main.url(forResource: file, withExtension: "ttf") else {
                    assertionFailure("\(file).ttf is not in the app; add Looks/Fonts to the sources in project.yml")
                    continue
                }
                CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
            }
        }
    }
}
#endif
