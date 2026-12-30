import Foundation
import Looks
import LooksStudio
import SwiftUI

// Takes pictures of looks as an iPhone 17 Pro Max would show them, and two of them as an iPhone 17 Pro would.
//
// usage: swift run LooksShots [look...]
//        swift run LooksShots pages [page...] [look...]
//        swift run LooksShots english ...  any of these in English, into `shots-english`
//        swift run LooksShots attachments
//        swift run LooksShots descent     how a request was done, into `descent`: the pictures that are shown to others
//        swift run LooksShots emblems     the thing of every 2027 look alone, for tools/looks/icons.py
//        swift run LooksShots english story   the four screens of the README, into `story-english`
//
// The second one takes pictures of the pages of the settings only, which the first one takes along, too: `pages/<page>-light.png`,
// `-dark.png` and, on the smaller phone, `-largest.png`, each as long as the page is. What is on them is in LooksStudio/Pages.
//
// Writes into ~/Library/Caches/freefall/looks-work/shots/<look>: every phase in light and dark, at the usual and at the
// largest text size, `all.png` with all of them, `first-start.png`, `crowded.png` with everything at once and a long answer, both also
// as `-usual.png` on the smaller phone,
// `answer-<kind>-<light|dark>.png` with long answers, and `-open.png` with the same unfolded,
// `job.png` and `job-asking.png` with the steps of a longer request, `motion-*.png` with the stage from loud to quiet and step by step, and `island.png`.

private let started = ContinuousClock.now
private let isEnglish = CommandLine.arguments.dropFirst().first == "english"
private let arguments = CommandLine.arguments.dropFirst(isEnglish ? 2 : 1)
private let language = isEnglish ? Language.english : .turkish
if arguments.first == "attachments" {
    try Fonts.register()
    let camera = try Camera()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/attachments\(isEnglish ? "-english" : "")")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let taste = Taste(look: Look.altimeter.id, family: nil, size: .system)
    let sample = try camera.photograph(Emblem(look: .glacier, phase: .listening, level: 0.6), size: CGSize(width: 120, height: 120), scale: 1, isDark: true)
    guard let jpeg = NSBitmapImageRep(cgImage: sample).representation(using: .jpeg, properties: [:]) else { throw NoStage(look: taste.look) }
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        for name in ["empty", "photo", "file", "menu"] {
            var state = Samples.used
            if name == "photo" { state.tray?.items = [.photo(jpeg)] }
            if name == "file" { state.tray?.items = [.file(isEnglish ? "Hiking route.pdf" : "Yürüyüş rotası.pdf")] }
            if name == "menu" { state.tray?.mode = .choosing }
            for scheme in [ColorScheme.light, .dark] {
                album.add(try screen(state, taste, .large, scheme, .usual, camera), folder.appending(path: "\(name)-\(scheme).png"))
            }
        }
        return album
    }
    try await album.write()
    exit(0)
}
if arguments.first == "story" {
    try Fonts.register()
    let camera = try Camera()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/story\(isEnglish ? "-english" : "")")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let taste = Taste(look: Look.altimeter.id, family: nil, size: .system)
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        for (name, state) in Samples.story {
            for scheme in [ColorScheme.light, .dark] {
                // so loud that the needle leaves the sign below it free
                let home = HomeScreen(state: state, level: { 0.76 }, actions: .none)
                album.add(try photograph(home, taste, .large, scheme, .large, camera), folder.appending(path: "\(name)-\(scheme).png"))
            }
        }
        return album
    }
    try await album.write()
    exit(0)
}
if arguments.first == "descent" {
    try Fonts.register()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/descent\(isEnglish ? "-english" : "")")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        for (name, descent) in DescentSamples.all {
            // as it is made on the phone for sharing
            let renderer = ImageRenderer(content: DescentPicture(descent))
            renderer.scale = 3
            guard let picture = renderer.cgImage else { throw NoStage(look: Look.altimeter.id) }
            album.add(picture, folder.appending(path: "\(name).png"))
        }
        return album
    }
    try await album.write()
    exit(0)
}
if arguments.first == "emblems" {
    try drawEmblems()
    exit(0)
}
private let isPagesOnly = arguments.first == "pages"
private let wanted = isPagesOnly ? arguments.dropFirst() : arguments
private let wantedPages = isPagesOnly ? wanted.filter { name in PageSamples.all.contains { $0.name == name } } : []
private let wantedLooks = wanted.filter { !wantedPages.contains($0) }
private let looks = wantedLooks.isEmpty ? Look.all : Look.all.filter { wantedLooks.contains($0.id.rawValue) }
guard wantedLooks.allSatisfy({ name in Look.all.contains { $0.id.rawValue == name } }) else {
    print("no such look; there are: \(Look.all.map(\.id.rawValue).joined(separator: ", ")), and these pages: \(PageSamples.all.map(\.name).joined(separator: ", "))")
    exit(1)
}

if let look = looks.first, looks.count == 1 {
    try Fonts.register()
    let camera = try Camera()
    let album = try Language.$rehearsed.withValue(language) {
        var album = isPagesOnly ? Album() : try photograph(look, with: camera)
        try photographPages(wantedPages.isEmpty ? PageSamples.all.map(\.name) : Array(wantedPages), wearing: look, with: camera, into: &album)
        return album
    }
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
                process.arguments = (isEnglish ? ["english"] : []) + (isPagesOnly ? ["pages"] + wantedPages : []) + [look.id.rawValue]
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
private func photographPages(_ names: [String], wearing look: Look, with camera: Camera, into album: inout Album) throws {
    let folder = folder(of: look).appending(path: "pages")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let taste = Taste(look: look.id, family: nil, size: .system)
    let schemes: [ColorScheme] = look.scheme.map { [$0] } ?? [.light, .dark]
    let kinds: [(DynamicTypeSize, Model, ColorScheme, String)] = schemes.map { (.large, .large, $0, "\($0)") } + [(.accessibility5, .usual, schemes[0], "largest")]
    for sample in PageSamples.all.filter({ names.contains($0.name) }).flatMap({ $0.samples(taste) }) {
        for (textSize, model, scheme, ending) in kinds {
            let picture = PagePicture(sample: sample, taste: taste, textSize: textSize, model: model)
            album.add(try camera.photograph(picture, size: picture.size, scale: 2, isDark: scheme == .dark), folder.appending(path: "\(sample.name)-\(ending).png"))
        }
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

private func folder(of look: Look) -> URL { URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/shots\(isEnglish ? "-english" : "")/\(look.id.rawValue)") }

private struct NoStage: Error { let look: Look.ID }

@MainActor
private func photograph(_ look: Look, with camera: Camera) throws -> Album {
    var album = Album()
    let folder = folder(of: look)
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
    for (name, state) in Samples.answers {
        for scheme in schemes {
            album.add(try screen(state, taste, .large, scheme, .large, camera), folder.appending(path: "answer-\(name)-\(scheme).png"))
            album.add(try unfolded(state, taste, .large, scheme, .large, camera), folder.appending(path: "answer-\(name)-\(scheme)-open.png"))
        }
    }
    album.add(try screen(Samples.answers[0].state, taste, .accessibility5, schemes[0], .usual, camera), folder.appending(path: "answer-largest.png"))
    album.add(try unfolded(Samples.answers[0].state, taste, .accessibility5, schemes[0], .usual, camera), folder.appending(path: "answer-largest-open.png"))
    album.add(try unfolded(Samples.crowdedAnswer, taste, .large, schemes[0], .usual, camera), folder.appending(path: "answer-crowded-open.png"))
    for scheme in schemes {
        let motion = MotionSheet(taste: taste, stage: stage)
        album.add(try camera.photograph(motion, size: motion.size, scale: 1, isDark: scheme == .dark), folder.appending(path: "motion-\(scheme).png"))
    }
    let island = IslandSheet(outfit: Outfit(look: look.id, family: nil, isDark: true))
    album.add(try camera.photograph(island, size: IslandSheet.size, scale: 1.5, isDark: true), folder.appending(path: "island.png"))
    return album
}

@MainActor
private func screen(_ state: HomeState, _ taste: Taste, _ textSize: DynamicTypeSize, _ scheme: ColorScheme, _ model: Model, _ camera: Camera) throws -> CGImage {
    try photograph(HomeScreen(state: state, level: { Samples.level }, actions: .none), taste, textSize, scheme, model, camera)
}

/// The same with the answer unfolded.
@MainActor
private func unfolded(_ state: HomeState, _ taste: Taste, _ textSize: DynamicTypeSize, _ scheme: ColorScheme, _ model: Model, _ camera: Camera) throws -> CGImage {
    try photograph(HomeScreen(unfolded: state), taste, textSize, scheme, model, camera)
}

@MainActor
private func photograph(_ home: HomeScreen, _ taste: Taste, _ textSize: DynamicTypeSize, _ scheme: ColorScheme, _ model: Model, _ camera: Camera) throws -> CGImage {
    let view = Phone(model) { home.wearing(taste) }
        .environment(\.frozenTime, Samples.time)
        .dynamicTypeSize(textSize)
    return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
}
