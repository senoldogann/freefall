import notify

/// Whether the phone is locked, as iOS tells its own services at once. An app hears of it only when its files are locked, ten seconds later
/// and more. Whether iOS tells an app the truth here is being tried (docs/proofs.md, N1): until then it is only written down, and nobody relies on it.
@MainActor
enum LockState {
    private static let token: Int32? = {
        var token: Int32 = 0
        return notify_register_check("com.apple.springboard.lockstate", &token) == NOTIFY_STATUS_OK ? token : nil
    }()

    /// 0: open. Nil if iOS does not say.
    static var raw: UInt64? {
        var state: UInt64 = 0
        guard let token, notify_get_state(token, &state) == NOTIFY_STATUS_OK else { return nil }
        return state
    }
}
