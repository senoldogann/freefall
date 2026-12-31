import Foundation
import Testing

struct TurnRoundTests {
    /// How it was done before, with four pieces put together: what comes out today has to be the same to the byte.
    private static func before(_ packet: Data) -> Data? {
        let bytes = [UInt8](packet)
        guard bytes.count >= 20, bytes[0] >> 4 == 4, bytes[9] == UInt8(IPPROTO_TCP), bytes[16..<20].elementsEqual([10, 7, 0, 1]) else { return nil }
        return Data(bytes[..<12] + bytes[16..<20] + bytes[12..<16] + bytes[20...])
    }

    /// TCP over IPv4 from 10.7.0.2 to 10.7.0.1, as iOS hands it to the tunnel, cut or filled to this length.
    private static func packet(of length: Int) -> Data {
        var bytes = (0..<max(length, 20)).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ 7) }
        bytes[0] = 0x45
        bytes[9] = UInt8(IPPROTO_TCP)
        bytes[12..<20] = [10, 7, 0, 2, 10, 7, 0, 1]
        return Data(bytes.prefix(length))
    }

    @Test("Only the two addresses change places")
    func addresses() throws {
        let header: [UInt8] = [0x45, 0, 0, 40, 0x12, 0x34, 0x40, 0, 64, 6, 0xAB, 0xCD, 10, 7, 0, 2, 10, 7, 0, 1]
        let rest = (0..<20).map { UInt8(200 + $0) }
        let turned = try #require(TurnRound.exchanged(Data(header + rest)))
        #expect([UInt8](turned) == Array(header[..<12]) + [10, 7, 0, 1, 10, 7, 0, 2] + rest)
    }

    @Test("Every length comes out as before, too short ones not at all", arguments: [0, 1, 19, 20, 21, 39, 40, 41, 1280, 8192])
    func lengths(length: Int) {
        let packet = Self.packet(of: length)
        #expect(TurnRound.exchanged(packet) == Self.before(packet))
        #expect((TurnRound.exchanged(packet) == nil) == (length < 20))
    }

    @Test("What is not TCP over IPv4 to the phone itself goes elsewhere", arguments: [
        (0, UInt8(0x60)), (0, 0x35), (9, 17), (9, 1), (16, 100), (17, 8), (18, 1), (19, 2),
    ])
    func elsewhere(at place: Int, value: UInt8) {
        var packet = Self.packet(of: 60)
        packet[place] = value
        #expect(TurnRound.exchanged(packet) == nil)
        #expect(Self.before(packet) == nil)
    }

    @Test("A slice is read from its own start, wherever that is", arguments: [1, 2, 3, 4, 7, 8, 13, 64])
    func slices(offset: Int) throws {
        for length in [19, 20, 40, 60, 1280] {
            let inner = Self.packet(of: length)
            let whole = Data(repeating: 0xEE, count: offset) + inner + Data(repeating: 0xEE, count: 9)
            let slice = whole[offset..<offset + length]
            try #require(slice.startIndex == offset)
            #expect(TurnRound.exchanged(slice) == Self.before(slice))
            #expect(TurnRound.exchanged(slice) == TurnRound.exchanged(inner))
            #expect(slice == inner)
        }
        let data = Self.packet(of: 64 + offset)
        #expect(TurnRound.exchanged(data[4..<64]) == Self.before(data[4..<64]))
    }

    @Test("What was handed in stays as it was, also when its bytes belong to somebody else")
    func untouched() throws {
        let bytes = [UInt8](Self.packet(of: 1280))
        let object = NSData(bytes: bytes, length: bytes.count)
        _ = try #require(TurnRound.exchanged(object as Data))
        #expect([UInt8](object as Data) == bytes)
        let memory = UnsafeMutableRawBufferPointer.allocate(byteCount: bytes.count, alignment: 1)
        defer { memory.deallocate() }
        memory.copyBytes(from: bytes)
        let borrowed = Data(bytesNoCopy: try #require(memory.baseAddress), count: memory.count, deallocator: .none)
        _ = try #require(TurnRound.exchanged(borrowed))
        #expect(memory.elementsEqual(bytes))
    }

    @Test("Turned back it is the packet that came, and as it is then addressed it does not come back again")
    func back() throws {
        let packet = Self.packet(of: 1280)
        var turned = try #require(TurnRound.exchanged(packet))
        // to 10.7.0.2 now
        #expect(TurnRound.exchanged(turned) == nil)
        let source = Array(turned[12..<16]), destination = Array(turned[16..<20])
        turned.replaceSubrange(12..<20, with: destination + source)
        #expect(turned == packet)
        // both ends the phone itself: it comes back twice and is the same
        var toItself = packet
        toItself[15] = 1
        #expect(TurnRound.exchanged(toItself).flatMap(TurnRound.exchanged) == toItself)
    }

    @Test("Ten thousand packets made by chance come out as before")
    func byChance() throws {
        var chance = Chance(seed: 2026)
        var turned = 0
        for _ in 0..<10_000 {
            let length = Int.random(in: 0...(Bool.random(using: &chance) ? 64 : 2000), using: &chance)
            let offset = Int.random(in: 0...16, using: &chance)
            var bytes = (0..<offset + length).map { _ in UInt8.random(in: .min ... .max, using: &chance) }
            // mostly what it looks for, with one thing wrong now and then, or hardly any would come back
            for (place, wanted) in [(0, 0x45), (9, 6), (16, 10), (17, 7), (18, 0), (19, 1)] as [(Int, UInt8)] where place < length {
                if Int.random(in: 0..<20, using: &chance) > 0 { bytes[offset + place] = wanted }
            }
            let packet = Data(bytes)[offset...]
            let now = TurnRound.exchanged(packet)
            try #require(now == Self.before(packet), "length \(length), offset \(offset)")
            if now != nil { turned += 1 }
        }
        #expect(turned > 3000 && turned < 9000, "\(turned) came back")
    }

    /// The same packets in every run (SplitMix64).
    private struct Chance: RandomNumberGenerator {
        var seed: UInt64

        mutating func next() -> UInt64 {
            seed &+= 0x9E37_79B9_7F4A_7C15
            var mixed = seed
            mixed = (mixed ^ (mixed >> 30)) &* 0xBF58_476D_1CE4_E5B9
            mixed = (mixed ^ (mixed >> 27)) &* 0x94D0_49BB_1331_11EB
            return mixed ^ (mixed >> 31)
        }
    }
}
