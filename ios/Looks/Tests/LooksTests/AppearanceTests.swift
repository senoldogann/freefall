import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@MainActor
@Suite("The gallery of looks")
struct AppearanceTests {
    @Test("a filter keeps the look that is looked at, or goes to the first one it lets through")
    func filter() {
        let start = Browsing.start(at: Look.altimeter.id)
        #expect(start.filtered(by: .glass, among: Look.all).viewed == Look.altimeter.id)
        #expect(start.filtered(by: .matte, among: Look.all).viewed == Look.hud.id)
        #expect(!LookFilter.light.fits(.hud) && LookFilter.dark.fits(.hud) && LookFilter.angular.fits(.poster))
    }

    @Test("no filter is offered that shows nothing", arguments: LookFilter.allCases)
    func useful(filter: LookFilter) {
        #expect(!LookFilter.useful(for: [.hud]).contains(.light))
        #expect(LookFilter.useful(for: Look.all).contains(filter) == Look.all.contains(where: filter.fits))
    }

    @Test("a long gallery begins short and can be opened, a short one is there in full")
    func part() {
        let start = Browsing.start(at: Look.altimeter.id)
        #expect(start.part(of: Look.all).count == 9 && start.opened().part(of: Look.all) == Look.all)
        #expect(start.part(of: Array(Look.all.prefix(12))).count == 12)
        #expect(Browsing.isLong(Look.all) && !Browsing.isLong(Look.classics))
    }

    @Test("pictures are what the phone would show, unless a filter or the look says otherwise")
    func scheme() {
        let taste = Taste(look: Look.altimeter.id, family: nil, size: .system)
        var state = AppearanceState(looks: Look.all, taste: taste, browsing: .start(at: taste.look), phoneScheme: .light, icon: nil)
        #expect(state.scheme(of: .altimeter) == .light && state.scheme(of: .hud) == .dark)
        state.browsing = state.browsing.filtered(by: .dark, among: state.looks)
        #expect(state.scheme(of: .altimeter) == .dark)
    }

    @Test("a small picture has something on it, and is drawn only once", arguments: Look.all)
    func still(look: Look) async throws {
        try Fonts.register()
        let stills = Stills(), key = Stills.Key(look: look.id, family: nil, scheme: look.scheme ?? .light)
        var drawn = try await stills.drawn(look, key, scale: 2)
        // one that came out empty is drawn again by whoever looks next
        for _ in 0..<3 where drawn == nil { drawn = try await stills.drawn(look, key, scale: 2) }
        let picture = try #require(drawn)
        #expect(picture.width == 250 && picture.height == 300)
        #expect(try await stills.drawn(look, key, scale: 2) === picture)
        let data = try #require(picture.dataProvider?.data as Data?)
        let shades = Dictionary(grouping: data.prefix(picture.bytesPerRow * 200).map { $0 / 16 }, by: \.self).mapValues(\.count)
        #expect(shades.count > 3, "\(shades)")
    }
}
