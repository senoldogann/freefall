import Foundation
import Network
import NetworkExtension

/// The tunnel of Freefall, which also writes down what becomes of the way it holds. What is on a page is counted and never written.
final class ProbeProvider: RouteProvider, @unchecked Sendable {
    private let watch = Watch()

    override func handleAppMessage(_ message: Data, completionHandler: ((Data?) -> Void)?) {
        let interface = virtualInterface?.index
        let watch = watch
        nonisolated(unsafe) let answer = completionHandler
        Task {
            guard let wish = try? JSONDecoder().decode(Trial.Wish.self, from: message) else { answer?(nil); return }
            switch wish {
            case let .begin(record):
                await watch.begin(record: record, interface: interface)
                answer?(Data())
            case .status: answer?(try? JSONEncoder().encode(await watch.status))
            case .log: answer?(Data(await watch.log.utf8))
            }
        }
    }

    override func stopTunnel(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        nonisolated(unsafe) let done = completionHandler
        let watch = watch
        Task {
            await watch.note("the tunnel is stopped, reason \(reason.rawValue)")
            done()
        }
    }

    override func sleep(completionHandler: @escaping () -> Void) {
        nonisolated(unsafe) let done = completionHandler
        let watch = watch
        Task {
            await watch.note("the phone falls asleep")
            done()
        }
    }

    override func wake() {
        let watch = watch
        Task { await watch.note("the phone wakes") }
    }
}

/// Opens the way, reads now and then and notices when it is gone.
actor Watch {
    private static let betweenTries = Duration.milliseconds(150)
    private static let betweenSigns = Duration.seconds(5)
    /// Every so many signs of life a page is read, and the services are let go after it every second time.
    private static let signsPerRead = 6
    private static let firstReads = 20

    private(set) var status = Trial.Status()
    private(set) var log = ""
    private let start = ContinuousClock.now
    private let paths = NWPathMonitor(prohibitedInterfaceTypes: [.other, .loopback])
    private var work: Task<Void, Never>?

    func note(_ text: String) {
        let time = (ContinuousClock.now - start).components.seconds
        log += "\(time) s: \(text)\n"
    }

    func begin(record: Data, interface: Int?) {
        guard work == nil else { return }
        guard let interface else {
            status.why = "no interface"
            return note("iOS does not say which interface the tunnel is")
        }
        paths.pathUpdateHandler = { [weak self] path in
            let ways = [(NWInterface.InterfaceType.wifi, "Wi-Fi"), (.cellular, "mobile data"), (.wiredEthernet, "a cable")].filter { path.usesInterfaceType($0.0) }.map(\.1)
            Task { await self?.moved(to: path.status == .satisfied ? ways : []) }
        }
        paths.start(queue: .global())
        let holder = Holder(interface: interface, record: record)
        work = Task {
            while !Task.isCancelled {
                await open(holder)
                await hold(holder)
            }
        }
    }

    private func moved(to ways: [String]) {
        status.isOnMobileDataOnly = ways == ["mobile data"]
        note("network: \(ways.isEmpty ? "none" : ways.joined(separator: " and "))")
    }

    private func open(_ holder: Holder) async {
        status.phase = status.openedAt == nil ? .opening : .lost
        while !Task.isCancelled {
            let answer = await holder.open()
            if answer.kind == "open" {
                status.phase = .open
                status.toOpen = status.toOpen ?? answer.ms
                status.openedAt = .now
                status.why = ""
                note("open, \(Int(answer.ms ?? 0)) ms, \(memory()) MB")
                return
            }
            let why = answer.why ?? "?"
            if why != status.why { note("not open: \(why)") }
            status.why = why
            try? await Task.sleep(for: Self.betweenTries)
        }
    }

    private func hold(_ holder: Holder) async {
        for _ in 0..<Self.firstReads { await read(holder) }
        note("the first \(Self.firstReads) readings: \(status.reads.map { String(Int($0)) }.joined(separator: " ")) ms, \(memory()) MB")
        var signs = 0, wasSilent = false
        while !Task.isCancelled {
            try? await Task.sleep(for: Self.betweenSigns)
            let state = await holder.state()
            guard state.isOpen == true else {
                status.losses += 1
                return note("LOST after \(Int(Date.now.timeIntervalSince(status.openedAt ?? .now))) s")
            }
            if (state.answers == false) != wasSilent {
                wasSilent.toggle()
                note(wasSilent ? "open, but nobody answers" : "it answers again")
            }
            signs += 1
            guard signs.isMultiple(of: Self.signsPerRead) else { continue }
            await read(holder)
            note("still open, \(status.reads.last.map { "\(Int($0)) ms for a page" } ?? "no page"), \(memory()) MB")
            if signs.isMultiple(of: Self.signsPerRead * 2) { _ = await holder.rest() }
        }
    }

    private func read(_ holder: Holder) async {
        let answer = await holder.count()
        if let ms = answer.ms, answer.kind == "count" { status.reads.append(ms) } else { note("no page: \(answer.why ?? "?")") }
        status.megabytes = memory()
    }

    /// What iOS counts against the 50 MB a tunnel may take.
    private func memory() -> Int {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { info in
            info.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) }
        }
        return result == KERN_SUCCESS ? Int(info.phys_footprint / 1_048_576) : 0
    }
}
