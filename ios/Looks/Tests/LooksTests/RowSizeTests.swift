import SwiftUI
import Testing

@testable import Looks

@Test("a row is small enough to be drawn on the phone, whose main thread has 1 MB of stack")
@MainActor
func rowSize() {
    #expect(MemoryLayout<ChatComposer.Body>.size < 4096)
    #expect(MemoryLayout<Look>.size <= 8)
    // it was 40472 when the settings ended the app
    #expect(MemoryLayout<RowFace.Body>.size < 4096)
}
