import Foundation
import Looks

/// A text of the app or of its widgets in the language of now. It is written in Turkish here, and in English in `Localizable.xcstrings` beside this file. What iOS shows
/// itself, such as the name of a shortcut, it looks up there without this.
func localized(_ text: String.LocalizationValue) -> String {
    String(localized: text, bundle: Language.now.bundle(in: .main))
}

/// For what is put together in another way in each language, such as a time with its Turkish ending.
func said(_ turkish: @autoclosure () -> String, _ english: @autoclosure () -> String) -> String {
    Language.now == .turkish ? turkish() : english()
}
