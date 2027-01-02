import Foundation
import Looks
import LooksStudio
import SwiftUI

// Takes pictures of looks as an iPhone 17 Pro Max would show them, and two of them as an iPhone 17 Pro would.
//
// usage: swift run LooksShots [look...]
//        swift run LooksShots pages [page...] [look...]
//        swift run LooksShots english ...  any of these in English, into `shots-english`
//        swift run LooksShots chats [look...]        the page of a chat in every state, into `chats`; mercury and ceramic if no look is named
//        swift run LooksShots chats speed [look]     how long each change takes while an answer is written
//        swift run LooksShots chat-list [look...]    the list of chats and its sheets, into `chat-list`
//        swift run LooksShots models [look...]       the choice of the model, into `models`
//        swift run LooksShots descent     how a request was done, into `descent`: the pictures that are shown to others
//        swift run LooksShots emblems     the thing of every 2027 look alone, for tools/looks/icons.py
//        swift run LooksShots english story   the four screens of the README, into `story-english`
//        swift run LooksShots english wall    one new-chat screen for every look, for the README wall, into `wall-english`

private let started = ContinuousClock.now
private let isEnglish = CommandLine.arguments.dropFirst().first == "english"
private let arguments = CommandLine.arguments.dropFirst(isEnglish ? 2 : 1)
private let language = isEnglish ? Language.english : .turkish

if arguments.first == "chats" {
    let isMeasuring = arguments.dropFirst().first == "speed"
    let names = arguments.dropFirst(isMeasuring ? 2 : 1)
    let chosen = Look.all.filter { names.contains($0.id.rawValue) }
    guard chosen.count == names.count else {
        print("no such look; there are: \(Look.all.map(\.id.rawValue).joined(separator: ", "))")
        exit(1)
    }
    if isMeasuring {
        try await measureChats(wearing: chosen.first ?? .mercury)
    } else {
        let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/chats\(isEnglish ? "-english" : "")")
        try await photographChats(wearing: chosen.isEmpty ? [.mercury, .ceramic] : chosen, in: folder, language: language)
    }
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
        let samples = ChatSamples.story
        try withChatTextSize(16) {
            for scheme in [ColorScheme.light, .dark] {
                let isDark = scheme == .dark
                let library = try Dictionary(uniqueKeysWithValues: LibraryPages.Kind.allCases.map { kind -> (LibraryPages.Kind, CGImage) in
                    let image = try camera.photograph(Phone(.large) { LibraryPages.screen(kind) }, size: Model.large.size, scale: 2, isDark: isDark)
                    album.add(image, folder.appending(path: "library-\(kind.rawValue)-\(scheme).png"))
                    return (kind, image)
                })
                for picture in samples.flatMap(\.pictures) {
                    if let kind = LibraryPages.Kind.matching(picture), let image = library[kind] {
                        ChatPictures.keep(image, for: picture)
                    }
                }
                for sample in samples {
                    let view = Phone(.large) { sample.screen.wearing(taste) }.environment(\.frozenTime, Samples.time).dynamicTypeSize(.large)
                    album.add(try camera.photograph(view, size: Model.large.size, scale: 2, isDark: isDark), folder.appending(path: "\(sample.name)-\(scheme).png"))
                }
            }
        }
        return album
    }
    try await album.write()
    exit(0)
}
if arguments.first == "wall" {
    try Fonts.register()
    let camera = try Camera()
    let folder = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/wall\(isEnglish ? "-english" : "")")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        let newChat = ChatSamples.story[0]
        try withChatTextSize(16) {
            for look in Look.all {
                let taste = Taste(look: look.id, family: nil, size: .system)
                let scheme: ColorScheme = look.scheme ?? (look == .altimeter || look == .poster ? .dark : .light)
                let view = Phone(.large) { newChat.screen.wearing(taste) }.environment(\.frozenTime, Samples.time).dynamicTypeSize(.large)
                album.add(try camera.photograph(view, size: Model.large.size, scale: 2, isDark: scheme == .dark), folder.appending(path: "\(look.id.rawValue).png"))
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
if arguments.first == "chat-list" {
    try await drawChatList(Array(arguments.dropFirst()))
    exit(0)
}
if arguments.first == "models" {
    try await drawModels(Array(arguments.dropFirst()))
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
    let schemes: [ColorScheme] = look.scheme.map { [$0] } ?? [.light, .dark]
    let stage = CGSize(width: 360, height: 360)
    for scheme in schemes {
        let motion = MotionSheet(taste: taste, stage: stage)
        album.add(try camera.photograph(motion, size: motion.size, scale: 1, isDark: scheme == .dark), folder.appending(path: "motion-\(scheme).png"))
    }
    let island = IslandSheet(outfit: Outfit(look: look.id, family: nil, isDark: true))
    album.add(try camera.photograph(island, size: IslandSheet.size, scale: 1.5, isDark: true), folder.appending(path: "island.png"))
    return album
}
