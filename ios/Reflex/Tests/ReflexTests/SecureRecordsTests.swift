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
        let handshakes: [Handshake]

        struct Handshake: Decodable {
            let context, hello_json, hello_sha256_hex, mac_proof_hex, app_proof_hex, ready_frame_hex: String
            let records: [Record]

            struct Record: Decodable {
                let direction, plaintext_json, frame_hex: String
                let sequence: UInt64
            }
        }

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
        key: UInt8 = 0, app: UInt8 = 1, mac: UInt8 = 2
    ) throws -> SecureRecords {
        try SecureRecords(
            role: role, context: context, pairKey: SymmetricKey(data: Data(repeating: key, count: 32)),
            appNonce: Data(repeating: app, count: 16), macNonce: Data(repeating: mac, count: 16)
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

    @Test func companionProofsAndReadyMatchTheSharedHandshake() throws {
        let url = try #require(Bundle.module.url(forResource: "secure_records", withExtension: "json"))
        let fixture = try JSONDecoder().decode(Fixture.self, from: Data(contentsOf: url))
        #expect(fixture.handshakes.count == 2)
        let key = SymmetricKey(data: try bytes(fixture.pair_key_hex))
        for vector in fixture.handshakes {
            let context = try #require(SecureRecords.Context(rawValue: vector.context))
            let hello = Data(vector.hello_json.utf8)
            let digest = CompanionProof.digest(hello)
            #expect(digest == vector.hello_sha256_hex)
            for role in [SecureRecords.Role.app, .mac] {
                let expected = role == .app ? vector.app_proof_hex : vector.mac_proof_hex
                let proof = try CompanionProof.make(key: key, role: role, context: context, app: fixture.app_nonce_hex, mac: fixture.mac_nonce_hex, digest: digest)
                #expect(proof == expected)
                let accepted = try CompanionProof.accepts(expected, key: key, role: role, context: context, app: fixture.app_nonce_hex, mac: fixture.mac_nonce_hex, digest: digest)
                #expect(accepted)
                let changed = CompanionProof.digest(hello + Data([32]))
                let acceptsChangedHello = try CompanionProof.accepts(expected, key: key, role: role, context: context, app: fixture.app_nonce_hex, mac: fixture.mac_nonce_hex, digest: changed)
                #expect(!acceptsChangedHello)
            }
            let app = try SecureRecords(role: .app, context: context, pairKey: key, appNonce: bytes(fixture.app_nonce_hex), macNonce: bytes(fixture.mac_nonce_hex))
            let reader = CompanionReader()
            let readyFrame = try bytes(vector.ready_frame_hex)
            let incoming = vector.records.filter { $0.direction == "mac-to-app" }.sorted { $0.sequence < $1.sequence }
            let outgoing = vector.records.filter { $0.direction == "app-to-mac" }.sorted { $0.sequence < $1.sequence }
            let greeting = Data(#"{"type":"hello","nonce":"\#(fixture.mac_nonce_hex)","proof":"\#(vector.mac_proof_hex)","secure_version":1}"#.utf8)
            var wire = greeting + Data([10]) + readyFrame
            for record in incoming { wire.append(try bytes(record.frame_hex)) }
            var ready = false, delivered = [Data]()
            try reader.receive(wire, greeting: { data in
                #expect(data == greeting)
                return app
            }, ready: {
                ready = true
                // The application may send its first protected message synchronously from Ready.
                for record in outgoing {
                    let frame = try reader.seal(Data(record.plaintext_json.utf8))
                    let expected = try bytes(record.frame_hex)
                    #expect(frame == expected)
                }
            }, record: {
                #expect(ready)
                delivered.append($0)
            })
            #expect(ready)
            #expect(delivered == incoming.map { Data($0.plaintext_json.utf8) })
        }
    }

    @Test func proofInputsMustBeCanonical() throws {
        let key = SymmetricKey(data: Data(repeating: 0, count: 32))
        let app = String(repeating: "00", count: 16), mac = String(repeating: "ab", count: 16)
        let digest = CompanionProof.digest(Data([1]))
        let valid = try CompanionProof.make(key: key, role: .mac, context: .entered, app: app, mac: mac, digest: digest)
        let acceptsUppercase = try CompanionProof.accepts(valid.uppercased(), key: key, role: .mac, context: .entered, app: app, mac: mac, digest: digest)
        #expect(!acceptsUppercase)
        #expect(throws: SecureRecords.Failure.material) {
            try CompanionProof.make(key: key, role: .mac, context: .entered, app: app, mac: mac.uppercased(), digest: digest)
        }
    }

    @Test func companionHexIsTwoLowercaseASCIIDigitsPerByte() {
        let allBytes = Data(UInt8.min...UInt8.max)
        let text = allBytes.companionHex
        #expect(text.utf8.count == 512)
        #expect(text.hasPrefix("00010203"))
        #expect(text.hasSuffix("fcfdfeff"))
        #expect(Data(companionHex: text, byteCount: 256) == allBytes)
        for invalid in ["", "0", "001", "0A", "+a", "-0", "g0", " 0", "٠١"] {
            #expect(Data(companionHex: invalid, byteCount: 1) == nil)
        }
    }

    @Test func generatedNonceHasTheWireFormatExpectedByBothEnds() throws {
        let nonce = CompanionProof.freshNonce()
        #expect(nonce.utf8.count == 32)
        let bytes = try CompanionProof.nonce(nonce)
        #expect(bytes.count == 16)
        #expect(bytes.companionHex == nonce)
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

    @Test func fragmentedGreetingAndRecordsAreDeliveredInOrder() throws {
        for stride in [1, 2, 4, 17, 1000] {
            let sender = try end(.mac), receiver = try end(.app)
            let reader = CompanionReader()
            let hello = Data(#"{"type":"hello"}"#.utf8)
            let frames = try sender.seal(Data(#"{"type":"ready"}"#.utf8)) + sender.seal(Data([1, 2])) + sender.seal(Data([3]))
            let wire = hello + Data([10]) + frames
            var greetings = [Data](), records = [Data]()
            var readyCount = 0
            var offset = 0
            while offset < wire.count {
                let next = min(offset + stride, wire.count)
                try reader.receive(wire[offset..<next], greeting: { data in
                    greetings.append(data)
                    return receiver
                }, ready: { readyCount += 1 }, record: { records.append($0) })
                offset = next
            }
            #expect(greetings == [hello])
            #expect(readyCount == 1)
            #expect(records == [Data([1, 2]), Data([3])])
        }
    }

    @Test func aBadGreetingOrHeaderCannotBeFollowedByAnyRecord() throws {
        let receiver = try end(.app)
        let greeting = Data(repeating: 65, count: 4097)
        let reader = CompanionReader()
        #expect(throws: SecureRecords.Failure.length) {
            try reader.receive(greeting, greeting: { _ in receiver }, ready: { Issue.record("unexpected ready") }, record: { _ in Issue.record("unexpected record") })
        }
        #expect(throws: SecureRecords.Failure.closed) {
            try reader.receive(Data([10]), greeting: { _ in receiver }, ready: { Issue.record("unexpected ready") }, record: { _ in Issue.record("unexpected record") })
        }
        let other = CompanionReader()
        #expect(throws: SecureRecords.Failure.length) {
            try other.receive(Data([65, 10, 0, 128, 0, 17]), greeting: { _ in receiver }, ready: { Issue.record("unexpected ready") }, record: { _ in Issue.record("unexpected record") })
        }
        #expect(throws: SecureRecords.Failure.closed) { try other.seal(Data([1])) }
    }

    @Test func rejectingTheGreetingOrFirstRecordStopsCoalescedDelivery() throws {
        let sender = try end(.mac)
        let wire = try Data([65, 10]) + sender.seal(Data(#"{"type":"pong"}"#.utf8)) + sender.seal(Data([2]))
        let reader = CompanionReader()
        var received = 0
        #expect(throws: SecureRecords.Failure.authentication) {
            try reader.receive(wire, greeting: { _ in throw SecureRecords.Failure.authentication }, ready: { Issue.record("unexpected ready") }, record: { _ in received += 1 })
        }
        #expect(received == 0)
        let other = CompanionReader()
        let receiver = try end(.app)
        #expect(throws: SecureRecords.Failure.authentication) {
            try other.receive(wire, greeting: { _ in receiver }, ready: { Issue.record("unexpected ready") }, record: { _ in received += 1 })
        }
        #expect(received == 0)
        #expect(throws: SecureRecords.Failure.closed) { try other.seal(Data([1])) }
    }

    @Test func applicationWritesWaitForReady() throws {
        let reader = CompanionReader(), sender = try end(.mac), receiver = try end(.app)
        #expect(throws: SecureRecords.Failure.closed) { try reader.seal(Data([1])) }
        try reader.receive(Data([65, 10]), greeting: { _ in receiver }, ready: { Issue.record("early ready") }, record: { _ in Issue.record("early record") })
        #expect(throws: SecureRecords.Failure.closed) { try reader.seal(Data([1])) }
        let first = try sender.seal(Data(#"{"type":"ready"}"#.utf8))
        try reader.receive(first, greeting: { _ in throw SecureRecords.Failure.authentication }, ready: {
            let frame = try reader.seal(Data([1]))
            let opened = try sender.open(frame)
            #expect(opened == Data([1]))
        }, record: { _ in Issue.record("unexpected record") })
    }

    @Test func unknownAuthenticatedApplicationKindDoesNotLoseTheNextRecord() throws {
        struct Message: Decodable {
            enum Kind: String, Decodable { case pong }
            let type: Kind
        }

        let reader = CompanionReader(), sender = try end(.mac), receiver = try end(.app)
        let unknown = Data(#"{"type":"future_fixture"}"#.utf8)
        let known = Data(#"{"type":"pong"}"#.utf8)
        let wire = try Data([65, 10]) + sender.seal(Data(#"{"type":"ready"}"#.utf8)) + sender.seal(unknown) + sender.seal(known)
        var delivered = 0, diagnostics = [String]()
        try reader.receive(wire, greeting: { _ in receiver }, ready: {}, record: { payload in
            if CompanionReader.decodeApplication(Message.self, from: payload, onFailure: { diagnostics.append($0) }) != nil {
                delivered += 1
            }
        })
        #expect(delivered == 1)
        #expect(diagnostics == ["type (\(unknown.count) bytes)"])
    }
}
