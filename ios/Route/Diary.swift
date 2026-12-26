import Foundation
import Synchronization

/// What became of the way into this phone, for whoever looks after Freefall. Outside nobody can look into this process, and iOS may end it
/// without a word, so it is written down and taken along by the app. Nothing that is on a screen or that the owner says is in it.
enum Diary {
    private static let key = "diary"
    private static let mostLines = 80
    private static let writing = Mutex(())

    static func note(_ text: String) {
        let line = "\(Date.now.formatted(.iso8601.time(includingFractionalSeconds: true))) \(text), \(megabytes) MB"
        writing.withLock { _ in
            let lines = UserDefaults.standard.stringArray(forKey: key) ?? []
            UserDefaults.standard.set(Array((lines + [line]).suffix(mostLines)), forKey: key)
        }
    }

    /// It begins anew afterwards.
    static func take() -> [String] {
        writing.withLock { _ in
            defer { UserDefaults.standard.removeObject(forKey: key) }
            return UserDefaults.standard.stringArray(forKey: key) ?? []
        }
    }

    /// What iOS counts against the 50 MB a tunnel may take.
    private static var megabytes: Int {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { info in
            info.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) }
        }
        return result == KERN_SUCCESS ? Int(info.phys_footprint / 1_048_576) : 0
    }
}
