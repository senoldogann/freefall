import Foundation

/// What this build of the app comes with. One signed with a free account has no packet tunnel and none of Apple's weather (`ios/free.yml`),
/// because Apple signs neither for such an account. Whether the tunnel is in the app tells the two apart.
enum Build {
    static let hasTunnel = holdsTunnel(Bundle.main.builtInPlugInsURL)
    static var hasWeather: Bool { hasTunnel }

    static func holdsTunnel(_ plugIns: URL?) -> Bool {
        plugIns.map { FileManager.default.fileExists(atPath: $0.appending(path: "FreefallRoute.appex").path) } ?? false
    }
}
