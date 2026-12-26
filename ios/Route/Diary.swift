import Foundation
import FreefallTailnet
import Synchronization

/// What became of the way into this phone, for whoever looks after Freefall. Outside nobody can look into this process, and iOS may end it
/// without a word, so it is written into a file at once and taken along by the app. Nothing that is on a screen or that the owner says is in
/// it.
enum Diary {
    private static let file = URL.applicationSupportDirectory.appending(path: "diary")
    private static let mostLines = 80, mostBytes = 64 << 10
    private static let writing = Mutex(())

    static func note(_ text: String) {
        let line = "\(Date.now.formatted(.iso8601.time(includingFractionalSeconds: true))) \(text), \(megabytes) MB\n"
        writing.withLock { _ in
            let path = file.path(percentEncoded: false)
            // whoever is ended a moment later has written it all the same
            let place = open(path, O_WRONLY | O_CREAT | O_APPEND, 0o600)
            guard place >= 0 else { return }
            defer { close(place) }
            if lseek(place, 0, SEEK_END) > mostBytes { ftruncate(place, 0) }
            _ = line.withCString { write(place, $0, strlen($0)) }
        }
    }

    /// It begins anew afterwards.
    static func take() -> [String] {
        writing.withLock { _ in
            let text = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
            try? FileManager.default.removeItem(at: file)
            return text.split(separator: "\n").suffix(mostLines).map(String.init)
        }
    }

    /// What iOS counts against the 50 MB a tunnel may take.
    static var megabytes: Int {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { info in
            info.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) }
        }
        return result == KERN_SUCCESS ? Int(info.phys_footprint / 1_048_576) : 0
    }

    /// The part of it that is Go's.
    static var ofGo: String {
        withUnsafeTemporaryAllocation(of: CChar.self, capacity: 200) { text in
            guard let start = text.baseAddress else { return "" }
            tailnet_memory(start, text.count)
            return String(cString: start)
        }
    }
}
