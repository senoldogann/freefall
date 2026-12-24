import AlarmKit

/// What an alarm or timer of ours carries along for the lock screen.
struct AlarmNote: AlarmMetadata {
    let isTimer: Bool
}
