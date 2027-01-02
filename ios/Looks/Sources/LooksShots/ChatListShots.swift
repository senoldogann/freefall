import Foundation
import Looks
import LooksStudio
import SwiftUI

/// Runs `body` with `ChatTextSize.key` temporarily set in this process only, restoring whatever was there before.
@MainActor
func withChatTextSize<T>(_ points: Double, _ body: () throws -> T) rethrows -> T {
    let defaults = UserDefaults.standard
    let previous = defaults.volatileDomain(forName: UserDefaults.argumentDomain)
    defaults.setVolatileDomain(previous.merging([ChatTextSize.key: points]) { _, ours in ours }, forName: UserDefaults.argumentDomain)
    defer { defaults.setVolatileDomain(previous, forName: UserDefaults.argumentDomain) }
    return try body()
}

/// Photographs `ChatListScreen`, `ChatsBar`, `GroupSheet` for `LooksShots chat-list [look]` at text sizes 13 and 16.
@MainActor
func drawChatList(_ args: [String]) async throws {
    try Fonts.register()
    let camera = try Camera()
    let isEnglish = CommandLine.arguments.dropFirst().first == "english"
    let language: Language = isEnglish ? .english : .turkish
    let looks = selectedLooks(from: args)
    let root = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/chat-list\(isEnglish ? "-english" : "")")
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        for look in looks {
            let folder = root.appending(path: look.id.rawValue)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let taste = Taste(look: look.id, family: nil, size: .system)
            let schemes: [ColorScheme] = look.scheme.map { [$0] } ?? [.light, .dark]
            for chatPoints in [13.0, 16.0] {
                let tag = Int(chatPoints)
                try withChatTextSize(chatPoints) {
                    for scheme in schemes {
                        album.add(try photographList(ChatListSamples.full, attention: .waiting, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "full-\(tag)-\(scheme).png"))
                        if chatPoints == 13.0 {
                            album.add(try photographList(ChatListSamples.searching, attention: .waiting, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "search-\(tag)-\(scheme).png"))
                            album.add(try photographList(ChatListSamples.choosing, attention: .none, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "choosing-\(tag)-\(scheme).png"))
                            album.add(try photographList(ChatListSamples.empty, attention: .none, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "empty-\(tag)-\(scheme).png"))
                            album.add(try photographGroupSheet(taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "group-sheet-\(tag)-\(scheme).png"))
                        }
                    }
                }
            }
            try withChatTextSize(16.0) {
                album.add(try photographList(ChatListSamples.full, attention: .waiting, taste: taste, textSize: .accessibility5, scheme: schemes[0], model: .usual, camera: camera), folder.appending(path: "full-largest.png"))
                album.add(try photographGroupSheet(taste: taste, textSize: .accessibility5, scheme: schemes[0], model: .usual, camera: camera), folder.appending(path: "group-sheet-largest.png"))
            }
        }
        return album
    }
    try await album.write()
    print("chat-list (\(looks.map(\.id.rawValue).joined(separator: ", "))) -> \(root.path())")
}

/// Photographs `BrainSheet` states for `LooksShots models [look]` at text sizes 13 and 16.
@MainActor
func drawModels(_ args: [String]) async throws {
    try Fonts.register()
    let camera = try Camera()
    let isEnglish = CommandLine.arguments.dropFirst().first == "english"
    let language: Language = isEnglish ? .english : .turkish
    let looks = selectedLooks(from: args)
    let root = URL.homeDirectory.appending(path: "Library/Caches/freefall/looks-work/models\(isEnglish ? "-english" : "")")
    let album = try Language.$rehearsed.withValue(language) {
        var album = Album()
        for look in looks {
            let folder = root.appending(path: look.id.rawValue)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let taste = Taste(look: look.id, family: nil, size: .system)
            let schemes: [ColorScheme] = look.scheme.map { [$0] } ?? [.light, .dark]
            for chatPoints in [13.0, 16.0] {
                let tag = Int(chatPoints)
                try withChatTextSize(chatPoints) {
                    for scheme in schemes {
                        album.add(try photographModelSheet(ChatListSamples.modelsFavorites, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "favorites-\(tag)-\(scheme).png"))
                        if chatPoints == 13.0 {
                            album.add(try photographModelSheet(ChatListSamples.modelsProvider, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "provider-\(tag)-\(scheme).png"))
                            album.add(try photographModelSheet(ChatListSamples.modelsWithoutMac, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "without-mac-\(tag)-\(scheme).png"))
                            album.add(try photographModelSheet(ChatListSamples.modelsSearch, taste: taste, textSize: .large, scheme: scheme, model: .large, camera: camera), folder.appending(path: "search-\(tag)-\(scheme).png"))
                        }
                    }
                }
            }
            try withChatTextSize(16.0) {
                album.add(try photographModelSheet(ChatListSamples.modelsFavorites, taste: taste, textSize: .accessibility5, scheme: schemes[0], model: .usual, camera: camera), folder.appending(path: "favorites-largest.png"))
            }
        }
        return album
    }
    try await album.write()
    print("models (\(looks.map(\.id.rawValue).joined(separator: ", "))) -> \(root.path())")
}

private func selectedLooks(from args: [String]) -> [Look] {
    guard !args.isEmpty else { return [.mercury, .ceramic] }
    let matched = Look.all.filter { args.contains($0.id.rawValue) }
    guard matched.count == args.count else {
        print("no such look; there are: \(Look.all.map(\.id.rawValue).joined(separator: ", "))")
        exit(1)
    }
    return matched
}

@MainActor
private func photographList(
    _ state: ChatListState,
    attention: ChatsAttention,
    taste: Taste,
    textSize: DynamicTypeSize,
    scheme: ColorScheme,
    model: Model,
    camera: Camera
) throws -> CGImage {
    let view = Phone(model) {
        ZStack(alignment: .bottom) {
            ChatListScreen(state: state, actions: .none)
            if !state.isChoosing { ChatsBar(selected: .chats, attention: attention, select: { _ in }, newChat: {}) }
        }
        .wearing(taste)
    }
    .environment(\.calendar, ChatListSamples.calendar)
    .environment(\.frozenTime, Samples.time)
    .dynamicTypeSize(textSize)
    return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
}

@MainActor
private func photographGroupSheet(
    taste: Taste,
    textSize: DynamicTypeSize,
    scheme: ColorScheme,
    model: Model,
    camera: Camera
) throws -> CGImage {
    let sheetHeight = model.size.height * 0.72
    let view = SheetPhone(model: model, sheetHeight: sheetHeight) {
        ChatListScreen(state: ChatListSamples.full, actions: .none)
    } sheet: {
        GroupSheet(draft: ChatListSamples.groupDraft, mode: .edit, actions: GroupSheetActions(save: { _ in }, cancel: {}, ungroup: {}))
    }
    .wearing(taste)
    .environment(\.calendar, ChatListSamples.calendar)
    .environment(\.frozenTime, Samples.time)
    .dynamicTypeSize(textSize)
    return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
}

@MainActor
private func photographModelSheet(
    _ state: BrainSheetState,
    taste: Taste,
    textSize: DynamicTypeSize,
    scheme: ColorScheme,
    model: Model,
    camera: Camera
) throws -> CGImage {
    // 75% of screen height as presented by `.presentationDetents([.fraction(0.75), .large])`
    let sheetHeight = model.size.height * 0.74
    let view = SheetPhone(model: model, sheetHeight: sheetHeight) {
        ChatListScreen(state: ChatListSamples.full, actions: .none)
    } sheet: {
        BrainSheet(state: state, actions: .none)
    }
    .wearing(taste)
    .environment(\.calendar, ChatListSamples.calendar)
    .environment(\.frozenTime, Samples.time)
    .dynamicTypeSize(textSize)
    return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
}

/// Simulates an iOS bottom sheet extending all the way to the bottom edge behind the home indicator.
private struct SheetPhone<Backdrop: View, Sheet: View>: View {
    let model: Model
    let sheetHeight: CGFloat
    @ViewBuilder let backdrop: () -> Backdrop
    @ViewBuilder let sheet: () -> Sheet

    var body: some View {
        ZStack(alignment: .bottom) {
            Phone(model) { backdrop() }
                .overlay { Color.black.opacity(0.45) }

            VStack(spacing: 0) {
                Capsule()
                    .fill(.soft.opacity(0.45))
                    .frame(width: 36, height: 5)
                    .padding(.top, 8)
                    .padding(.bottom, 4)
                sheet()
                    .padding(.bottom, 22)
            }
            .frame(maxWidth: .infinity)
            .frame(height: sheetHeight)
            .background(.page)
            .clipShape(UnevenRoundedRectangle(topLeadingRadius: 34, bottomLeadingRadius: 0, bottomTrailingRadius: 0, topTrailingRadius: 34, style: .continuous))
            .overlay(alignment: .top) {
                UnevenRoundedRectangle(topLeadingRadius: 34, bottomLeadingRadius: 0, bottomTrailingRadius: 0, topTrailingRadius: 34, style: .continuous)
                    .stroke(.line, lineWidth: 0.75)
                    .allowsHitTesting(false)
            }
        }
        .frame(width: model.size.width, height: model.size.height)
        .overlay(alignment: .bottom) { Capsule().fill(.primary).frame(width: 150, height: 5).padding(.bottom, 8) }
        .environment(\.locale, Language.now.locale)
    }
}
