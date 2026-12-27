import LocalAuthentication

/// Whether the owner himself is in front of the phone.
enum OwnerFace {
    /// The passcode is not enough, because the Mac knows it. False: he changed his mind.
    static func isHere(why: String) async throws -> Bool {
        let face = LAContext()
        face.localizedFallbackTitle = ""
        do {
            return try await face.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: why)
        } catch LAError.userCancel, LAError.appCancel, LAError.systemCancel {
            return false
        }
    }
}
