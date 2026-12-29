import LocalAuthentication

/// Whether the owner himself is in front of the phone.
enum OwnerFace {
    /// The passcode is not enough, because the Mac knows it. False: he changed his mind.
    static func isHere(why: String) async throws -> Bool { try await look(why: why) != nil }

    /// The same, with what iOS has confirmed, which opens what lies in the Keychain behind his face.
    static func look(why: String) async throws -> LAContext? {
        let face = LAContext()
        face.localizedFallbackTitle = ""
        do {
            return try await face.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: why) ? face : nil
        } catch LAError.userCancel, LAError.appCancel, LAError.systemCancel {
            return nil
        }
    }
}
