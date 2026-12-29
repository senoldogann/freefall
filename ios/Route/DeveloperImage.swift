import Foundation

/// Apple's developer image, without which iOS shows nobody its developer services. An update of iOS takes it away, and Xcode on a Mac would bring
/// it back. What is fetched for it here; how it is mounted stands in `mac/src/image.rs`, which takes nothing but the very bytes Apple has signed.
enum DeveloperImage {
    enum Trouble: Error {
        case noDisk(Int), noTicket(String)
    }

    /// The image as Xcode 27.1 has it. Apple offers it only inside of Xcode, so it comes from those who keep it for others.
    private static let disk = "https://raw.githubusercontent.com/doronz88/DeveloperDiskImage/d35005adb77a9912fcacda65873cd7f08fb72f7f/PersonalizedImages/Xcode_iOS_DDI_Cryptex/Image.dmg"
    /// Where Xcode asks, too.
    private static let signer = "https://gs.apple.com/TSS/controller?action=2"
    private static let kept = URL.cachesDirectory.appending(path: "developer-image.dmg")

    /// 20 MB, fetched on Wi-Fi only and kept until they have been used.
    static func fetched() async throws -> URL {
        if FileManager.default.fileExists(atPath: kept.path(percentEncoded: false)) { return kept }
        let (file, answer) = try await URLSession.shared.download(for: try request(to: disk))
        guard let status = (answer as? HTTPURLResponse)?.statusCode, status == 200 else { throw Trouble.noDisk((answer as? HTTPURLResponse)?.statusCode ?? 0) }
        try FileManager.default.createDirectory(at: .cachesDirectory, withIntermediateDirectories: true)
        try FileManager.default.moveItem(at: file, to: kept)
        return kept
    }

    static func forget() {
        try? FileManager.default.removeItem(at: kept)
    }

    /// Apple makes it out for this phone alone.
    static func ticket(for question: Data) async throws -> Data {
        var asked = try request(to: signer)
        asked.httpMethod = "POST"
        asked.httpBody = question
        asked.setValue("text/xml; charset=\"utf-8\"", forHTTPHeaderField: "Content-Type")
        asked.setValue("no-cache", forHTTPHeaderField: "Cache-Control")
        return try ticket(in: try await URLSession.shared.data(for: asked).0)
    }

    /// `STATUS=0&MESSAGE=SUCCESS&REQUEST_STRING=<a list>`, or a number and a sentence for a refusal.
    static func ticket(in answer: Data) throws -> Data {
        let mark = Data("&REQUEST_STRING=".utf8)
        guard let start = answer.range(of: mark)?.upperBound else {
            let status = String(decoding: answer.prefix(40), as: UTF8.self).prefixMatch(of: /STATUS=(\d+)/)?.1
            throw Trouble.noTicket(status.map { "status \($0)" } ?? "no status")
        }
        let list = try PropertyListSerialization.propertyList(from: answer[start...], format: nil) as? [String: Any]
        guard let ticket = list?["Cryptex1,Ticket"] as? Data else { throw Trouble.noTicket("it is not in there") }
        return ticket
    }

    private static func request(to address: String) throws -> URLRequest {
        guard let address = URL(string: address) else { throw URLError(.badURL) }
        var request = URLRequest(url: address, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 60)
        request.allowsCellularAccess = false
        return request
    }
}
