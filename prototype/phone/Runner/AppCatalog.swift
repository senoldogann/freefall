import Foundation

/// Installed apps by every name the owner or the model may use for them.
struct AppCatalog: Decodable {
    struct App: Decodable {
        let bundleID: String
        let names: [String]
    }

    let apps: [App]

    /// `apps.json` is written by `tools/app_catalog.py`.
    static func bundled() throws -> AppCatalog {
        guard let url = Bundle(for: PhoneIO.self).url(forResource: "apps", withExtension: "json") else {
            throw CocoaError(.fileNoSuchFile, userInfo: [NSLocalizedDescriptionKey: "apps.json is missing; run tools/app_catalog.py"])
        }
        return try JSONDecoder().decode(AppCatalog.self, from: Data(contentsOf: url))
    }

    func bundleID(named name: String) -> String? {
        let wanted = name.lowercased(with: Locale(identifier: "tr_TR"))
        let wantedPlain = name.lowercased()
        return apps.first { app in
            app.names.contains { $0.lowercased(with: Locale(identifier: "tr_TR")) == wanted || $0.lowercased() == wantedPlain }
        }?.bundleID
    }

    /// Only these apps can be opened in the session.
    func limited(to bundleIDs: [String]) -> AppCatalog { AppCatalog(apps: apps.filter { bundleIDs.contains($0.bundleID) }) }

    /// One name per app, for the model.
    var shortList: String { apps.compactMap(\.names.first).joined(separator: ", ") }
}
