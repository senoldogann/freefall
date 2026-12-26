import ActivityKit
import Foundation

extension AlertConfiguration {
    /// The same alert, but the island stays open until another one comes. ActivityKit has this and does not declare it, so it is written
    /// into the alert's own coded form while the app runs: an iOS that no longer knows it leaves the alert as it was.
    func staying() throws -> (alert: AlertConfiguration, coded: String) {
        // the compiler knows nothing of the coding and would take it for impossible
        let (alert, type): (Any, Any) = (self, AlertConfiguration.self)
        guard let coded = alert as? any Encodable, let kind = type as? any Decodable.Type else { throw Unknown.coding }
        let data = try JSONEncoder().encode(coded)
        guard var fields = try JSONSerialization.jsonObject(with: data) as? [String: Any] else { throw Unknown.form }
        let before = String(decoding: data, as: UTF8.self)
        guard fields["automaticDismissOption"] != nil else { throw Unknown.field(before) }
        fields["automaticDismissOption"] = ["never": [String: String]()]
        let changed = try JSONSerialization.data(withJSONObject: fields)
        let made: Any = try JSONDecoder().decode(kind, from: changed)
        guard let staying = made as? AlertConfiguration else { throw Unknown.form }
        return (staying, before)
    }

    enum Unknown: Error {
        case coding, form, field(String)
    }
}
