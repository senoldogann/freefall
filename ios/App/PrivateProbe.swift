#if DEBUG
// Asks the phone what it can break: private symbols, classes, XPC services, registry internals and file access,
// all through dlopen/dlsym and the runtime, so nothing here is linked or present in Release builds.

import Foundation
import UIKit

// RTLD_DEFAULT is a C macro and never reaches Swift; the value is the same everywhere.
private enum RTLD {
    static var defaultHandle: UnsafeMutableRawPointer { UnsafeMutableRawPointer(bitPattern: -2)! }
}

enum PrivateProbe {
    static func run(_ emit: (String) -> Void) {
        emit("start \(Date())")
        battery(emit)
        clipboard(emit)
        symbols(emit)
        services(emit)
        classes(emit)
        files(emit)
        inject(emit)
        emit("end")
    }

    // MARK: - Battery internals (IORegistry, loaded dynamically to avoid linking IOKit)

    private static func battery(_ emit: (String) -> Void) {
        guard let iokit = dlopen("/System/Library/Frameworks/IOKit.framework/IOKit", RTLD_LAZY),
              let matchSym = dlsym(iokit, "IOServiceMatching"),
              let getSym = dlsym(iokit, "IOServiceGetMatchingService"),
              let propSym = dlsym(iokit, "IORegistryEntryCreateCFProperty"),
              let relSym = dlsym(iokit, "IOObjectRelease") else {
            emit("battery: IOKit symbols missing")
            return
        }
        let ioServiceMatching = unsafeBitCast(matchSym, to: (@convention(c) (UnsafePointer<CChar>) -> OpaquePointer?).self)
        let ioServiceGetMatchingService = unsafeBitCast(getSym, to: (@convention(c) (UInt32, OpaquePointer?) -> UInt32).self)
        let ioRegistryProperty = unsafeBitCast(propSym, to: (@convention(c) (UInt32, CFString, CFAllocator?, UInt32) -> UnsafeRawPointer?).self)
        let ioObjectRelease = unsafeBitCast(relSym, to: (@convention(c) (UInt32) -> Int32).self)

        guard let matching = "AppleSmartBattery".withCString({ ioServiceMatching($0) }) else { emit("battery: no match"); return }
        let service = ioServiceGetMatchingService(0, matching)
        guard service != 0 else { emit("battery: no service"); return }
        defer { _ = ioObjectRelease(service) }
        for key in ["InstantAmperage", "Voltage", "Temperature", "CurrentCapacity", "MaxCapacity",
                    "DesignCapacity", "CycleCount", "ExternalConnected", "PermanentFailureStatus", "ApplePlatformOSModel"] {
            if let raw = ioRegistryProperty(service, key as CFString, nil, 0) {
                let value = Unmanaged<AnyObject>.fromOpaque(raw).takeRetainedValue()
                emit("battery \(key)=\(value)")
            }
        }
    }

    private static func clipboard(_ emit: (String) -> Void) {
        emit("clipboard changeCount=\(UIPasteboard.general.changeCount)")
    }

    // MARK: - Private symbols, asked by name

    private static func symbols(_ emit: (String) -> Void) {
        let frames = [
            "IOMobileFramebuffer": "/System/Library/PrivateFrameworks/IOMobileFramebuffer.framework/IOMobileFramebuffer",
            "AudioServerPlugIn": "/System/Library/PrivateFrameworks/AudioServerPlugIn.framework/AudioServerPlugIn",
            "CoreTelephony": "/System/Library/Frameworks/CoreTelephony.framework/CoreTelephony",
            "SpringBoardServices": "/System/Library/PrivateFrameworks/SpringBoardServices.framework/SpringBoardServices",
            "SpringBoardHome": "/System/Library/PrivateFrameworks/SpringBoardHome.framework/SpringBoardHome",
        ]
        var handles: [String: UnsafeMutableRawPointer?] = [:]
        for (name, path) in frames {
            let handle = dlopen(path, RTLD_NOW | RTLD_GLOBAL)
            handles[name] = handle
            emit("dlopen \(name): \(handle == nil ? "FAILED" : "ok")")
        }
        let wanted: [(String, String)] = [
            ("IOHIDPostEvent", ""),
            ("IOHIDEventCreateDigitizerEvent", ""),
            ("IOHIDEventSystemClientCreate", ""),
            ("IOHIDEventSystemClientQueueEvent", ""),
            ("IOMobileFramebufferGetImage", "IOMobileFramebuffer"),
            ("IOMobileFramebufferGetDefault", "IOMobileFramebuffer"),
            ("IOMobileFramebufferOpen", "IOMobileFramebuffer"),
            ("AudioServerPlugInCreate", "AudioServerPlugIn"),
            ("CAAudioStreamCreate", "AudioServerPlugIn"),
            ("bootstrap_look_up", ""),
            ("task_get_bootstrap_port", ""),
            ("xpc_connection_create_machine", ""),
            ("xpc_connection_create", ""),
        ]
        for (symbol, frame) in wanted {
            let handle = frame.isEmpty ? nil : handles[frame]
            let found = handle.map { dlsym($0, symbol) } ?? dlsym(RTLD.defaultHandle, symbol)
            emit("symbol \(symbol): \(found == nil ? "missing" : "found")")
        }
    }

    // MARK: - Daemons by name, through the bootstrap

    private static func services(_ emit: (String) -> Void) {
        guard let portSym = dlsym(RTLD.defaultHandle, "task_get_bootstrap_port"),
              let bootSym = dlsym(RTLD.defaultHandle, "bootstrap_look_up"),
              let taskSym = dlsym(RTLD.defaultHandle, "mach_task_self") else { emit("bootstrap: missing"); return }
        let getPort = unsafeBitCast(portSym, to: (@convention(c) (UInt32, UnsafeMutablePointer<UInt32>) -> Int32).self)
        let lookUp = unsafeBitCast(bootSym, to: (@convention(c) (UInt32, UnsafePointer<CChar>, UnsafeMutablePointer<UInt32>) -> Int32).self)
        let taskSelf = unsafeBitCast(taskSym, to: (@convention(c) () -> UInt32).self)
        var port: UInt32 = 0
        guard getPort(taskSelf(), &port) == 0 else { emit("bootstrap: no port"); return }
        for name in ["com.apple.locationd", "com.apple.notificationcenter", "com.apple.springboard",
                     "com.apple.backboard", "com.apple.coreaudiod", "com.apple.debugserver",
                     "com.apple.instruments.remoteserver", "com.apple.assertiond"] {
            var service: UInt32 = 0
            let result = name.withCString { lookUp(port, $0, &service) }
            emit("service \(name): \(result == 0 ? "visible" : "code \(result)")")
        }
    }

    // MARK: - Private classes and the methods on them

    private static func classes(_ emit: (String) -> Void) {
        let checks: [(String, [String])] = [
            ("CTCall", []),
            ("CTCallCenter", ["currentCalls"]),
            ("CTServerConnection", []),
            ("SBApplicationController", ["openApplicationForBundleIdentifier:", "openApplicationWithBundleIdentifier:", "killApplicationWithBundleIdentifier:", "applicationForBundleIdentifier:"]),
            ("SBIconListView", ["moveIcon:toRow:column:", "insertIcon:atRow:column:", "removeIconFromList:"]),
            ("FBSceneView", []),
            ("_FBDynamicIslandController", []),
            ("FBDynamicIslandView", []),
            ("CKConversationController", ["sendMessage:"]),
            ("FBSServiceFacility", []),
        ]
        for (name, selectors) in checks {
            guard let cls = NSClassFromString(name) else { emit("class \(name): missing"); continue }
            let object = cls as AnyObject
            let asked = selectors.map { "\($0):\(object.responds(to: NSSelectorFromString($0)) ? "yes" : "no")" }.joined(separator: " ")
            emit("class \(name): present \(asked)")
        }
    }

    // MARK: - Files the sandbox should not let us see

    private static func files(_ emit: (String) -> Void) {
        for path in ["/var/mobile/Library/SMS/sms.db", "/var/mobile/Library/AddressBook/AddressBook.sqlitedb",
                     "/var/mobile/Library/Contacts/Contacts/passbook", "/var/root/", "/private/var/mobile/Library/Caches"] {
            emit("file \(path): \(FileManager.default.isReadableFile(atPath: path) ? "readable" : "hidden")")
        }
    }

    // MARK: - Safe IOHID client availability check (no unverified ABI invocation)

    private static func inject(_ emit: (String) -> Void) {
        guard let createSym = dlsym(RTLD.defaultHandle, "IOHIDEventSystemClientCreate") else {
            emit("inject: IOHIDEventSystemClientCreate missing"); return
        }
        let create = unsafeBitCast(createSym, to: (@convention(c) (CFAllocator?) -> UnsafeRawPointer?).self)
        emit("inject: creating client")
        guard let client = create(nil) else { emit("inject: client FAILED"); return }
        _ = Unmanaged<AnyObject>.fromOpaque(client).takeRetainedValue()
        let hasQueue = dlsym(RTLD.defaultHandle, "IOHIDEventSystemClientQueueEvent") != nil
        let hasDigitizer = dlsym(RTLD.defaultHandle, "IOHIDEventCreateDigitizerEvent") != nil
        emit("inject: client ok, queue=\(hasQueue), digitizer=\(hasDigitizer)")
    }
}
#endif
