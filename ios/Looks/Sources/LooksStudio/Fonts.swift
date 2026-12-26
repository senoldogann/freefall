#if os(macOS)
import CoreText
import Foundation

/// Makes the bundled families known to a program on the Mac. On the phone `UIAppFonts` does that.
public enum Fonts {
    public struct Unreadable: Error {
        public let file: String
        public let reason: String
    }

    /// Next to the sources, because the package does not carry them: the app and its widgets take them from here.
    public static let folder = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../Fonts").standardized

    private static let registered: Result<Void, any Error> = Result {
        for file in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil) where file.pathExtension == "ttf" {
            var failure: Unmanaged<CFError>?
            guard !CTFontManagerRegisterFontsForURL(file as CFURL, .process, &failure) else { continue }
            guard let error = failure?.takeRetainedValue(), CFErrorGetCode(error) != CTFontManagerError.alreadyRegistered.rawValue else { continue }
            throw Unreadable(file: file.lastPathComponent, reason: "\(error)")
        }
    }

    public static func register() throws {
        try registered.get()
    }
}
#endif
