import Foundation
import Looks
import LooksStudio
import SwiftUI

// Takes pictures of looks as an iPhone 17 Pro Max would show them, and two of them as an iPhone 17 Pro would.
//
// usage: swift run LooksShots [look...]
//        swift run LooksShots emblems     the thing of every 2027 look alone, for tools/looks/icons.py
//
// Writes into ~/Library/Caches/freefall/looks-work/shots/<look>: every phase in light and dark, at the usual and at the
// largest text size, `all.png` with all of them, `first-start.png`, `crowded.png` with everything at once and a long answer, both also
// as `-usual.png` on the smaller phone,
// `job.png` and `job-asking.png` with the steps of a longer request, `motion-*.png` with the stage from loud to quiet and step by step, `island.png`, and the page "Görünüm" as `page-*.png`.

private let started = ContinuousClock.now
if CommandLine.arguments.dropFirst().first == "emblems" {
    try drawEmblems()
    exit(0)
}
private let wanted = CommandLine.arguments.dropFirst()
private let looks = wanted.isEmpty ? Look.all : Look.all.filter { wanted.contains($0.id.rawValue) }
guard !looks.isEmpty else {
    print("no such look; there are: \(Look.all.map(\.id.rawValue).joined(separator: ", "))")
    exit(1)
}

if let look = looks.first, looks.count == 1 {
    try Fonts.register()
    let album = try photograph(look, with: Camera())
    try await album.write()
} else {
    try await photographEach(of: looks, atOnce: 4)
}
print("\(looks.map(\.id.rawValue).joined(separator: ", ")) in \((ContinuousClock.now - started).formatted(.units(allowed: [.seconds])))")

/// Core Animation draws for one thread only, so several looks are left to several processes.
private func photographEach(of looks: [Look], atOnce most: Int) async throws {
    struct Failed: Error { let look: Look.ID }
    var waiting = looks[...]
    try await withThrowingTaskGroup(of: Void.self) { group in
        func startNext() {
            guard let look = waiting.popFirst() else { return }
            group.addTask {
                let process = Process()
                process.executableURL = URL(filePath: CommandLine.arguments[0])
                process.arguments = [look.id.rawValue]
                try await withCheckedThrowingContinuation { (done: CheckedContinuation<Void, any Error>) in
                    process.terminationHandler = { $0.terminationStatus == 0 ? done.resume() : done.resume(throwing: Failed(look: look.id)) }
                    do { try process.run() } catch { done.resume(throwing: error) }
                }
            }
        }
        for _ in 0..<most { startNext() }
        while try await group.next() != nil { startNext() }
    }
}

@MainActor
private func drawEmblems() throws {
    try Fonts.register()
    let camera = try Camera()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/emblems")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    for look in Look.materials + Look.icons {
        for (phase, level) in [(Phase.idle, 0.0), (.listening, 0.5)] {
            let isDark = look.scheme == .dark
            let picture = try camera.photograph(Emblem(look: look, phase: phase, level: level).environment(\.frozenTime, Samples.time), size: CGSize(width: 300, height: 300), scale: 4, isDark: isDark)
            guard let data = NSBitmapImageRep(cgImage: picture).representation(using: .png, properties: [:]) else { throw NoStage(look: look.id) }
            try data.write(to: folder.appending(path: "\(look.id.rawValue)-\(phase.rawValue).png"))
        }
    }
}

private struct NoStage: Error { let look: Look.ID }

@MainActor
private func photograph(_ look: Look, with camera: Camera) throws -> Album {
    var album = Album()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/shots/\(look.id.rawValue)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let taste = Taste(look: look.id, family: nil, size: .system)
    guard let stage = Survey.parts(of: Samples.home(.working), wearing: taste, at: .large, on: .large)[.stage]?.first?.size else { throw NoStage(look: look.id) }
    // some looks exist only in light or only in dark
    let schemes: [ColorScheme] = look.scheme.map { [$0] } ?? [.light, .dark]
    var rows: [[CGImage]] = []
    for (textSize, ending) in [(DynamicTypeSize.large, ""), (.accessibility5, "-largest")] {
        for scheme in schemes {
            rows.append(try Phase.allCases.map { phase in
                let image = try screen(Samples.home(phase), taste, textSize, scheme, .large, camera)
                album.add(image, folder.appending(path: "\(phase.rawValue)-\(scheme)\(ending).png"))
                return image
            })
        }
    }
    if let sheet = contactSheet(of: rows) { album.add(sheet, folder.appending(path: "all.png")) }
    for (state, name) in [(Samples.used, "used"), (Samples.firstStart, "first-start"), (Samples.crowded, "crowded"), (Samples.job(.working), "job"), (Samples.job(.asking), "job-asking")] {
        album.add(try screen(state, taste, .large, schemes[0], .large, camera), folder.appending(path: "\(name).png"))
    }
    for (state, name) in [(Samples.firstStart, "first-start"), (Samples.crowded, "crowded")] {
        album.add(try screen(state, taste, .large, schemes[0], .usual, camera), folder.appending(path: "\(name)-usual.png"))
    }
    for scheme in schemes {
        let motion = MotionSheet(taste: taste, stage: stage)
        album.add(try camera.photograph(motion, size: motion.size, scale: 1, isDark: scheme == .dark), folder.appending(path: "motion-\(scheme).png"))
        let page = AppearancePage(taste: .constant(taste), icon: IconChoice(current: look.id) { _ in }).wearing(taste).environment(\.locale, Locale(identifier: "tr_TR"))
        // as long as it is with two looks in a row
        let height = 1480 + 640 * CGFloat((Look.classics.count + 1) / 2 + (Look.materials.count + 1) / 2 + (Look.icons.count + 1) / 2)
        // 31 looks make a long page; scale 1 keeps the picture under the Metal texture limit of 16384
        album.add(try camera.photograph(page, size: CGSize(width: 440, height: min(height, 12000)), scale: 1, isDark: scheme == .dark), folder.appending(path: "page-\(scheme).png"))
    }
    let island = IslandSheet(outfit: Outfit(look: look.id, family: nil, isDark: true))
    album.add(try camera.photograph(island, size: IslandSheet.size, scale: 1.5, isDark: true), folder.appending(path: "island.png"))
    return album
}

@MainActor
private func screen(_ state: HomeState, _ taste: Taste, _ textSize: DynamicTypeSize, _ scheme: ColorScheme, _ model: Model, _ camera: Camera) throws -> CGImage {
    let view = Phone(model) { HomeScreen(state: state, level: { Samples.level }, actions: .none).wearing(taste) }
        .environment(\.frozenTime, Samples.time)
        .dynamicTypeSize(textSize)
    return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
}
