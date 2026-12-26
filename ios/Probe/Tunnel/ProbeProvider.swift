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
            await watch.fallsAsleep()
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
    /// So many signs in a row without an answer, and the way counts as dead although nobody has closed it.
    private static let mostSilence = 6
    /// On disk, because the most interesting end of a trial is that iOS ends this process.
    private static let file = URL.documentsDirectory.appending(path: "trial.log")

    private(set) var status = Trial.Status()
    private(set) var log: String
    private let start = Date.now
    private let paths = NWPathMonitor(prohibitedInterfaceTypes: [.other, .loopback])
    private var work: Task<Void, Never>?
    private var offlineSince: Date?

    init() {
        log = (try? String(contentsOf: Self.file, encoding: .utf8)) ?? ""
        if !log.isEmpty { log += "THE TUNNEL WAS STARTED ANEW\n" }
    }

    func note(_ text: String) {
        let line = "\(Date.now.formatted(date: .omitted, time: .standard)) \(text)\n"
        log += line
        // readable on a locked phone, too, once it was unlocked after its start
        try? Data(log.utf8).write(to: Self.file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    func begin(record: Data, interface: Int?) {
        guard work == nil else { return }
        guard let interface else { return note("iOS does not say which interface the tunnel is") }
        log = ""
        note("begun, \(memory()) MB")
        paths.pathUpdateHandler = { [weak self] path in
            let network: Trial.Network = switch true {
            case path.status != .satisfied: .none
            case path.usesInterfaceType(.wifi): .wifi
            case path.usesInterfaceType(.cellular): .mobile
            default: .other
            }
            Task { await self?.moved(to: network) }
        }
        paths.start(queue: .global())
        let holder = Holder(interface: interface, record: record)
        work = Task {
            while !Task.isCancelled {
                await open(holder)
                await hold(holder)
                await holder.drop()
            }
        }
    }

    private func moved(to network: Trial.Network) {
        guard network != status.network else { return }
        status.network = network
        note("network: \(network.rawValue)")
        if network == .none {
            status.wasOffline = true
            offlineSince = .now
            status.backSince = nil
        } else if status.openedOver != nil {
            if status.isBack, let offlineSince { status.outage = max(status.outage, Int(Date.now.timeIntervalSince(offlineSince))) }
            status.isBack = true
            status.backSince = .now
            offlineSince = nil
        }
    }

    /// Only a phone with a dark screen does.
    func fallsAsleep() {
        status.hasBeenLocked = status.hasBeenLocked || status.isBack
        note("the phone falls asleep")
    }

    private func open(_ holder: Holder) async {
        status.phase = status.openedOver == nil ? .opening : .lost
        var last = "", offlineSince: Date?
        while !Task.isCancelled {
            // on Wi-Fi it would open for a reason that is known already
            guard status.openedOver != nil || ![.unknown, .wifi].contains(status.network) else {
                try? await Task.sleep(for: Self.betweenTries)
                continue
            }
            offlineSince = status.network == .none ? offlineSince ?? .now : nil
            status.secondsInVain = offlineSince.map { Int(Date.now.timeIntervalSince($0)) } ?? 0
            status.tries += 1
            let answer = await holder.open()
            if answer.kind == "open" {
                status.phase = .open
                status.toOpen = status.toOpen ?? answer.ms
                status.openedOver = status.openedOver ?? status.network
                // he may have been faster than the door
                if status.network != .none { (status.isBack, status.backSince) = (true, status.backSince ?? .now) }
                note("OPEN at \(answer.port ?? 0) after \(Int(answer.ms ?? 0)) ms, network \(status.network.rawValue), \(memory()) MB")
                return
            }
            let why = answer.why ?? "?"
            if why != last { note("not open: \(why)") }
            last = why
            try? await Task.sleep(for: Self.betweenTries)
        }
    }

    private func hold(_ holder: Holder) async {
        let opened = Date.now
        for _ in 0..<Self.firstReads { guard await read(holder, isNoted: false) else { break } }
        note("first readings: \(status.reads.prefix(Self.firstReads).map { String(Int($0)) }.joined(separator: " ")) ms, \(memory()) MB")
        var signs = 0, silent = 0
        while !Task.isCancelled {
            try? await Task.sleep(for: Self.betweenSigns)
            let state = await holder.state()
            guard state.isOpen == true else { return lost(after: opened, "closed") }
            if state.answers == true {
                if silent > 0 { note("it answers again after \(silent) signs") }
                silent = 0
                status.phase = .open
            } else {
                silent += 1
                status.phase = .silent
                if silent == 1 {
                    status.silences += 1
                    note("open, but nobody answers")
                }
                if silent == Self.mostSilence { return lost(after: opened, "silent") }
                continue
            }
            signs += 1
            guard signs.isMultiple(of: Self.signsPerRead) else { continue }
            _ = await read(holder, isNoted: true)
            if signs.isMultiple(of: Self.signsPerRead * 2) { _ = await holder.rest() }
        }
    }

    private func lost(after opened: Date, _ how: String) {
        status.losses += 1
        note("LOST (\(how)) after \(Int(Date.now.timeIntervalSince(opened))) s, network \(status.network.rawValue)")
    }

    /// Whether there was a page with something on it.
    private func read(_ holder: Holder, isNoted: Bool) async -> Bool {
        let answer = await holder.look()
        status.megabytes = memory()
        guard answer.kind == "looked", let ms = answer.ms, let things = answer.things else {
            note("NO page: \(answer.why ?? "?")")
            return false
        }
        status.hasBeenLocked = status.hasBeenLocked || answer.isLocked == true
        if isNoted || things == 0 {
            note("\(things == 0 ? "EMPTY page" : "page of \(things) things"), \(Int(ms)) ms\(answer.wasAnew == true ? " with the services opened for it" : ""), \(answer.isLocked == true ? "locked" : "unlocked"), \(memory()) MB")
        }
        guard things > 0 else { return false }
        if answer.wasAnew != true { status.reads.append(ms) }
        return true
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
