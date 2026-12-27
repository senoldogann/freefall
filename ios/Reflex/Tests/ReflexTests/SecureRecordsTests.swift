import CryptoKit
import Foundation
import Testing

@testable import Reflex

@Suite("The two ends of a companion record")
struct SecureRecordsTests {
    private struct Fixture: Decodable {
        let version: Int
        let pair_key_hex, app_nonce_hex, mac_nonce_hex: String
        let vectors: [Vector]

        struct Vector: Decodable {
            let name, context, direction: String
            let sequence: UInt64
            let plaintext_hex, frame_hex: String
        }
    }

    private func bytes(_ hex: String) throws -> Data {
        enum BadHex: Error { case invalid }
        var rest = hex[...], data = Data()
        while !rest.isEmpty {
            guard rest.count >= 2, let byte = UInt8(rest.prefix(2), radix: 16) else { throw BadHex.invalid }
            data.append(byte)
            rest = rest.dropFirst(2)
        }
        return data
    }

    private func end(
        _ role: SecureRecords.Role, _ context: SecureRecords.Context = .entered,
        key: UInt8 = 0, app: UInt8 = 1, mac: UInt8 = 2, limit: UInt64 = .max
    ) throws -> SecureRecords {
        try SecureRecords(
            role: role, context: context, pairKey: SymmetricKey(data: Data(repeating: key, count: 32)),
            appNonce: Data(repeating: app, count: 16), macNonce: Data(repeating: mac, count: 16), recordLimit: limit
        )
    }

    @Test func bothEndsMatchTheSharedFramesByteForByte() throws {
        let url = try #require(Bundle.module.url(forResource: "secure_records", withExtension: "json"))
        let fixture = try JSONDecoder().decode(Fixture.self, from: Data(contentsOf: url))
        #expect(fixture.version == 1)
        var used = Set<String>()
        for context in [SecureRecords.Context.entered, .called] {
            func endpoint(_ role: SecureRecords.Role) throws -> SecureRecords {
                try SecureRecords(
                    role: role, context: context, pairKey: SymmetricKey(data: bytes(fixture.pair_key_hex)),
                    appNonce: bytes(fixture.app_nonce_hex), macNonce: bytes(fixture.mac_nonce_hex)
                )
            }
            let app = try endpoint(.app), mac = try endpoint(.mac)
            for direction in ["app-to-mac", "mac-to-app"] {
                let (sender, receiver) = direction == "app-to-mac" ? (app, mac) : (mac, app)
                let vectors = fixture.vectors.filter { $0.context == context.rawValue && $0.direction == direction }
                    .sorted { $0.sequence < $1.sequence }
                #expect(!vectors.isEmpty)
                for (i, vector) in vectors.enumerated() {
                    #expect(vector.sequence == UInt64(i))
                    let plain = try bytes(vector.plaintext_hex), frame = try bytes(vector.frame_hex)
                    let sealed = try sender.seal(plain)
                    #expect(sealed == frame)
                    let bodyLength = try receiver.bodyLength(header: frame.prefix(4))
                    #expect(bodyLength == frame.count - 4)
                    // Embedded slices can have a nonzero start index.
                    let slice = (Data([0]) + frame).dropFirst()
                    let opened = try receiver.open(slice)
                    #expect(opened == plain)
                    used.insert(vector.name)
                }
            }
        }
        #expect(used.count == fixture.vectors.count)
    }

    @Test func rejectsInvalidKeyOrChallengeWidths() {
        for (k, a, m) in [(31, 16, 16), (33, 16, 16), (32, 15, 16), (32, 17, 16), (32, 16, 15), (32, 16, 17)] {
            #expect(throws: SecureRecords.Failure.material) {
                try SecureRecords(
                    role: .app, context: .called, pairKey: SymmetricKey(data: Data(repeating: 0, count: k)),
                    appNonce: Data(repeating: 1, count: a), macNonce: Data(repeating: 2, count: m)
                )
            }
        }
    }

    private func expectClosed(_ end: SecureRecords) {
        #expect(throws: SecureRecords.Failure.closed) { try end.seal(Data()) }
        #expect(throws: SecureRecords.Failure.closed) { try end.open(Data()) }
        #expect(throws: SecureRecords.Failure.closed) { try end.bodyLength(header: Data([0, 0, 0, 16])) }
    }

    @Test func everyPartOfTheSessionMustMatch() throws {
        let frame = try end(.app).seal(Data([42]))
        for receiver in try [
            end(.app), end(.mac, .called), end(.mac, key: 3), end(.mac, app: 4), end(.mac, mac: 5),
        ] {
            #expect(throws: SecureRecords.Failure.authentication) { try receiver.open(frame) }
            expectClosed(receiver)
        }
    }

    @Test func recordsAreAcceptedOnlyOnceAndInOrder() throws {
        let sender = try end(.app), receiver = try end(.mac), fresh = try end(.mac)
        let first = try sender.seal(Data([1])), second = try sender.seal(Data([2]))
        let value = try receiver.open(first)
        #expect(value == Data([1]))
        #expect(throws: SecureRecords.Failure.authentication) { try receiver.open(first) }
        #expect(throws: SecureRecords.Failure.authentication) { try fresh.open(second) }
        expectClosed(receiver)
        expectClosed(fresh)
    }

    @Test func checksBodyAndTagBeforeReturningAnything() throws {
        let frame = try end(.mac).seal(Data([1, 2, 3]))
        for index in [4, frame.count - 1] {
            var damaged = frame
            damaged[index] ^= 1
            let reader = try end(.app)
            #expect(throws: SecureRecords.Failure.authentication) { try reader.open(damaged) }
            expectClosed(reader)
        }
        for mismatch in [frame.dropLast(), frame + Data([0]), Data()] {
            let reader = try end(.app)
            #expect(throws: SecureRecords.Failure.length) { try reader.open(mismatch) }
            expectClosed(reader)
        }
    }

    @Test func rejectsBadLengthsFromJustTheHeader() throws {
        // Tag is 16 bytes; the largest body is 0x00800010 bytes including its tag.
        for header in [[0, 0, 0], [0, 0, 0, 16, 0], [0, 0, 0, 0], [0, 0, 0, 15], [0, 128, 0, 17], [255, 255, 255, 255]] as [[UInt8]] {
            let reader = try end(.app)
            #expect(throws: SecureRecords.Failure.length) { try reader.bodyLength(header: Data(header)) }
            expectClosed(reader)
        }
    }

    @Test func largestPermittedPayloadRoundTripsAndOneMoreIsRefused() throws {
        let sender = try end(.app), receiver = try end(.mac)
        let plaintext = Data(repeating: 7, count: 8 * 1024 * 1024)
        let frame = try sender.seal(plaintext)
        #expect(frame.prefix(4) == Data([0, 128, 0, 16]))
        let opened = try receiver.open(frame)
        #expect(opened == plaintext)
        #expect(throws: SecureRecords.Failure.length) { try sender.seal(plaintext + Data([1])) }
        expectClosed(sender)
    }

    @Test func exhaustingEitherDirectionClosesBothImmediately() throws {
        // A smaller ceiling exercises the same terminal increment without replaying 2^64 records.
        let sender = try end(.app, limit: 1), receiver = try end(.mac, limit: 1)
        let frame = try sender.seal(Data([42]))
        expectClosed(sender)
        let plain = try receiver.open(frame)
        #expect(plain == Data([42]))
        expectClosed(receiver)
    }
}
