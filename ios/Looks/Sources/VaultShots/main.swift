import Foundation
import ImageIO
import Looks
import LooksStudio
import SwiftUI
import UniformTypeIdentifiers

// Draws the vault ("Kasa") in two looks, and one picture with all of it.
//
// usage: swift run VaultShots <folder>

struct Usage: Error {}
struct Unwritable: Error { let file: URL }

/// One picture: its number and name, and how it is taken for a look, light or dark.
struct Shot {
    let name: String
    let take: @MainActor (Taste, ColorScheme, DynamicTypeSize, Model) throws -> CGImage
}

guard let path = CommandLine.arguments.dropFirst().first else { throw Usage() }
let folder = URL(filePath: path)
try Fonts.register()
let camera = try Camera()

@MainActor
func page(_ name: String, _ file: String) -> Shot {
    Shot(name: file) { taste, scheme, textSize, model in
        guard let sample = PageSamples.all.first(where: { $0.name == "vault" })?.samples(taste).first(where: { $0.name == name }) else { throw Usage() }
        let picture = PagePicture(sample: sample, taste: taste, textSize: textSize, model: model)
        return try camera.photograph(picture, size: picture.size, scale: 2, isDark: scheme == .dark)
    }
}

@MainActor
func screen(_ file: String, _ content: @escaping @MainActor () -> some View) -> Shot {
    Shot(name: file) { taste, scheme, textSize, model in
        let view = Phone(model) { content().wearing(taste) }.environment(\.frozenTime, Samples.time).dynamicTypeSize(textSize)
        return try camera.photograph(view, size: model.size, scale: 2, isDark: scheme == .dark)
    }
}

let locked = page("vault-locked", "1-kasa-kilitli"), open = page("vault", "1-kasa-acik"), entry = page("vault-entry", "2-giris")
let card = page("vault-card", "3-kart-ekle"), start = page("vault-start", "4-ilk-acilis")
let asking = screen("5-giris-onayi") { VaultSignInScreen(signIn: VaultMoments.signIn) }
let freedom = screen("2-giris-planlarda-sormaz") { VaultFreedomScreen(question: "Planlı işlerde Mercan Market'e sormadan gireyim mi?", place: "mercan.example") }
let app = screen("5-girerken-uygulama") { HomeScreen(state: VaultMoments.signingIn, level: { 0 }, actions: .none) }
let island = Shot(name: "5-girerken-ada") { taste, scheme, _, _ in
    let view = SigningInPicture(outfit: Outfit(look: taste.look, family: nil, isDark: scheme == .dark)).environment(\.frozenTime, Samples.time)
    return try camera.photograph(view, size: Model.large.size, scale: 2, isDark: scheme == .dark)
}
let pay = screen("6-odeme") { VaultPayScreen(purchase: VaultMoments.purchase) }

func write(_ image: CGImage, to file: URL) throws {
    try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    guard let target = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw Unwritable(file: file) }
    CGImageDestinationAddImage(target, image, nil)
    guard CGImageDestinationFinalize(target) else { throw Unwritable(file: file) }
}

let sections: [(title: String, shots: [Shot])] = [
    ("1  Kasa, kilitli ve açık", [locked, open]), ("2  Bir giriş, ve “Planlı işte sormam” seçilince", [entry, freedom]), ("3  Kart ekleme", [card]), ("4  İlk açılış", [start]),
    ("5  Giriş yaparken", [asking, island, app]), ("6  Ödemeden önce", [pay]),
]
var taken: [String: CGImage] = [:]
for look in [Look.altimeter, .drop, .ink] {
    let taste = Taste(look: look.id, family: nil, size: .system)
    for shot in sections.flatMap(\.shots) {
        for scheme in [ColorScheme.light, .dark] {
            let image = try shot.take(taste, scheme, .large, .large)
            taken["\(look.id.rawValue)-\(scheme)-\(shot.name)"] = image
            try write(image, to: folder.appending(path: "\(look.id.rawValue)/\(shot.name)-\(scheme == .dark ? "koyu" : "acik").png"))
        }
    }
    // the smaller phone, and the largest letters
    for shot in [open, entry, freedom, card, start, asking, pay] { try write(shot.take(taste, .light, .large, .usual), to: folder.appending(path: "kontrol/\(look.id.rawValue)-\(shot.name)-kucuk-telefon.png")) }
    for shot in [open, entry, freedom, card, start, asking, pay] { try write(shot.take(taste, .light, .accessibility5, .usual), to: folder.appending(path: "kontrol/\(look.id.rawValue)-\(shot.name)-en-buyuk-yazi.png")) }
}

struct Overview: View {
    let rows: [(name: String, key: String)]
    let sections: [(title: String, shots: [Shot])]
    let taken: [String: CGImage]

    var body: some View {
        VStack(alignment: .leading, spacing: 72) {
            ForEach(rows, id: \.key) { row in
                VStack(alignment: .leading, spacing: 28) {
                    Text(row.name).font(.system(size: 40, weight: .bold))
                    HStack(alignment: .top, spacing: 56) {
                        ForEach(sections, id: \.title) { section in
                            VStack(alignment: .leading, spacing: 18) {
                                Text(section.title).font(.system(size: 34, weight: .semibold)).lineLimit(1).fixedSize()
                                HStack(alignment: .top, spacing: 20) { ForEach(section.shots, id: \.name) { shot in phone(row.key + shot.name) } }
                            }
                        }
                    }
                }
            }
        }
        .foregroundStyle(.black)
        .padding(64)
        .fixedSize()
        .background(Color(white: 0.8))
    }

    @ViewBuilder
    private func phone(_ key: String) -> some View {
        if let image = taken[key] {
            Image(decorative: image, scale: 2).clipShape(.rect(cornerRadius: 40)).overlay { RoundedRectangle(cornerRadius: 40).strokeBorder(.black.opacity(0.25), lineWidth: 1) }
        }
    }
}

let overview = Overview(rows: [("Damla, açık", "drop-light-"), ("Mürekkep, koyu", "ink-dark-")], sections: sections, taken: taken)
let host = NSHostingView(rootView: overview)
try write(camera.photograph(overview, size: host.fittingSize, scale: 1, isDark: false), to: folder.appending(path: "overview.png"))
print("written to \(folder.path())", host.fittingSize)
