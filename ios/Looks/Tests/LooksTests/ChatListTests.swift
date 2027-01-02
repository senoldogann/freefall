import Foundation
import LooksStudio
import SwiftUI
import Testing

@testable import Looks

@Suite("Chat list state, grouping, days, search and tints")
struct ChatListTests {
    private static let calendar: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Istanbul") ?? .gmt
        return calendar
    }()

    private func moment(_ year: Int, _ month: Int, _ day: Int, _ hour: Int, _ minute: Int) -> Date {
        Self.calendar.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)) ?? .distantPast
    }

    private var now: Date { moment(2027, 1, 10, 12, 0) }

    @Test("under-way rows put asking first, then phone, working, waiting, and include grouped chats")
    func underWayOrder() {
        let groupID = UUID()
        let group = ChatGroup(id: groupID, name: "Gezi", glyph: .place, tint: .blue, isOpen: false)
        let waiting = ChatRow(id: UUID(), title: "Sırada", standing: .waitingForPhone(since: now.addingTimeInterval(-10)), line: "", group: nil, at: now.addingTimeInterval(-10))
        let working = ChatRow(id: UUID(), title: "Arıyor", standing: .working(.searching, since: now.addingTimeInterval(-30)), line: "", group: groupID, at: now.addingTimeInterval(-30))
        let phone = ChatRow(id: UUID(), title: "Ekranda", standing: .usingPhone(since: now.addingTimeInterval(-20)), line: "", group: nil, at: now.addingTimeInterval(-20))
        let asking = ChatRow(id: UUID(), title: "Soruyor", standing: .asking(since: now.addingTimeInterval(-90)), line: "Onay", group: groupID, at: now.addingTimeInterval(-90))
        let done = ChatRow(id: UUID(), title: "Bitti", standing: .done, line: "Tamam", group: nil, at: now)

        let state = ChatListState(rows: [waiting, working, done, phone, asking], groups: [group], notices: [], needsPermission: false, search: nil, isOlderOpen: false, now: now)
        #expect(state.underWay.map(\.title) == ["Soruyor", "Ekranda", "Arıyor", "Sırada"])
        #expect(state.hasWaiting)
        #expect(state.standing(of: groupID) == .asking)
        // under-way chats stand only in "Sürüyor", while their group keeps its count and standing
        #expect(state.rows(in: groupID).isEmpty)
        #expect(state.count(of: groupID) == 2)
        #expect(state.group(of: asking)?.id == groupID)
        #expect(state.group(of: phone) == nil)
    }

    @Test("day buckets separate Bugün, Dün, Son 7 gün and Daha eski, leaving grouped and active chats out")
    func dayBuckets() {
        let groupID = UUID()
        let group = ChatGroup(id: groupID, name: "İş", glyph: .calendar, tint: .green, isOpen: true)
        let today = ChatRow(id: UUID(), title: "Bugün", standing: .done, line: "a", group: nil, at: moment(2027, 1, 10, 9, 0))
        let yesterday = ChatRow(id: UUID(), title: "Dün", standing: .done, line: "b", group: nil, at: moment(2027, 1, 9, 18, 0))
        let fourDays = ChatRow(id: UUID(), title: "Dört gün", standing: .done, line: "c", group: nil, at: moment(2027, 1, 6, 15, 0))
        let sevenDays = ChatRow(id: UUID(), title: "Yedi gün", standing: .done, line: "d", group: nil, at: moment(2027, 1, 3, 8, 0))
        let eightDays = ChatRow(id: UUID(), title: "Sekiz gün", standing: .done, line: "e", group: nil, at: moment(2027, 1, 2, 23, 0))
        let inGroup = ChatRow(id: UUID(), title: "Grupta", standing: .done, line: "f", group: groupID, at: moment(2027, 1, 10, 11, 0))
        let active = ChatRow(id: UUID(), title: "Sürüyor", standing: .usingPhone(since: now), line: "g", group: nil, at: now)

        let state = ChatListState(rows: [eightDays, sevenDays, fourDays, yesterday, today, inGroup, active], groups: [group], notices: [], needsPermission: false, search: nil, isOlderOpen: false, now: now)
        let sections = state.daySections(in: Self.calendar)
        #expect(sections.map(\.bucket) == [.today, .yesterday, .lastWeek])
        #expect(sections[0].rows.map(\.title) == ["Bugün"])
        #expect(sections[1].rows.map(\.title) == ["Dün"])
        #expect(sections[2].rows.map(\.title) == ["Dört gün", "Yedi gün"])
        #expect(state.olderRows(in: Self.calendar).map(\.title) == ["Sekiz gün"])
        #expect(state.rows(in: groupID).map(\.title) == ["Grupta"])
    }

    @Test("search matches titles and lines without regard to case or Turkish letters, including closed groups and older chats")
    func searchMatches() {
        let groupID = UUID()
        let group = ChatGroup(id: groupID, name: "Kapalı", glyph: .folder, tint: .grey, isOpen: false)
        let rows = [
            ChatRow(id: UUID(), title: "Şemsiye gerekir mi?", standing: .done, line: "Akşam yağmur başlıyor.", group: nil, at: now),
            ChatRow(id: UUID(), title: "Müzik listesi", standing: .done, line: "Çalışma için sakin parçalar", group: groupID, at: moment(2026, 12, 1, 10, 0)),
        ]
        let state = ChatListState(rows: rows, groups: [group], notices: [], needsPermission: false, search: "SEMSIYE yagmur", isOlderOpen: false, now: now)
        #expect(state.searchResults().map(\.title) == ["Şemsiye gerekir mi?"])

        var closedSearch = state
        closedSearch.search = "muzik calisma"
        #expect(closedSearch.searchResults().map(\.title) == ["Müzik listesi"])

        var emptySearch = state
        emptySearch.search = "bisiklet"
        #expect(emptySearch.searchResults().isEmpty)
    }

    /// A closed group and the fold hide some from him, but "Tümü" says all.
    @Test("all means every chat, and while he searches only what was found")
    func choosingAll() {
        let hidden = ChatGroup(id: UUID(), name: "Kapalı", glyph: .folder, tint: .grey, isOpen: false)
        let rows = [("Müzik listesi", hidden.id), ("Fatura", nil), ("Eski fatura", nil)].enumerated().map { at, one in
            ChatRow(id: UUID(), title: one.0, standing: .done, line: "", group: one.1, at: now.addingTimeInterval(-86_400 * 20 * Double(at)))
        }
        var state = ChatListState(rows: rows, groups: [hidden], notices: [], needsPermission: false, search: nil, isOlderOpen: false, now: now)
        #expect(!state.isChoosing && !state.hasChosenAll)
        state.chosen = []
        #expect(state.isChoosing && state.choosable == Set(rows.map(\.id)) && !state.hasChosenAll)
        state.chosen = state.choosable
        #expect(state.hasChosenAll)
        state.search = "fatura"
        #expect(state.choosable == Set(rows.dropFirst().map(\.id)))
    }

    @Test("elapsed time formats seconds, minutes and hours in Turkish and English")
    func elapsedFormatting() {
        let base = now
        Language.$rehearsed.withValue(.turkish) {
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-40), to: base) == "40 sn")
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-185), to: base) == "3 dk")
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-7_200), to: base) == "2 sa")
        }
        Language.$rehearsed.withValue(.english) {
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-40), to: base) == "40s")
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-185), to: base) == "3m")
            #expect(ElapsedClock.format(from: base.addingTimeInterval(-7_200), to: base) == "2h")
        }
    }

    @Test("every group tint meets 3:1 sign contrast on ground, page and card in every look and variant", arguments: Look.all.flatMap { look in Variant.all(of: look).map { (look, $0) } })
    func groupTintContrast(look: Look, variant: Variant) {
        let surfaces: [(String, Shade)] = [
            ("ground", look.palette.ground.shade(variant.scheme, variant.contrast)),
            ("page", look.palette.page.shade(variant.scheme, variant.contrast)),
            ("card", look.palette.card.shade(variant.scheme, variant.contrast)),
        ]
        for tint in ChatGroup.Tint.allCases {
            let shade = tint.swatch.shade(variant.scheme, variant.contrast)
            for (name, ground) in surfaces {
                let ratio = Contrast.ratio(shade, on: ground, over: ground)
                #expect(ratio >= 3.0, "\(tint.rawValue) on \(look.id.rawValue).\(name) (\(variant)) is \(ratio.formatted(.number.precision(.fractionLength(2)))) to 1, needs 3.0")
            }
        }
    }

    @Test("the clock runs from 00.00 to 23.59 and follows the change of the clocks", arguments: [
        ("GMT", ["00.00", "12.00", "06.59", "07.00", "05.59", "06.00", "23.59", "21.05"], ["12:00 AM", "12:00 PM", "6:59 AM", "7:00 AM", "5:59 AM", "6:00 AM", "11:59 PM", "9:05 PM"]),
        ("Europe/Istanbul", ["03.00", "15.00", "09.59", "10.00", "08.59", "09.00", "02.59", "00.05"], ["3:00 AM", "3:00 PM", "9:59 AM", "10:00 AM", "8:59 AM", "9:00 AM", "2:59 AM", "12:05 AM"]),
        ("America/New_York", ["19.00", "07.00", "01.59", "03.00", "01.59", "01.00", "18.59", "17.05"], ["7:00 PM", "7:00 AM", "1:59 AM", "3:00 AM", "1:59 AM", "1:00 AM", "6:59 PM", "5:05 PM"]),
    ])
    func clocks(zone: String, turkish: [String], english: [String]) {
        let moments = [
            "2026-01-01T00:00:00Z", "2026-01-01T12:00:00Z", "2026-03-08T06:59:59Z", "2026-03-08T07:00:00Z",
            "2026-11-01T05:59:59Z", "2026-11-01T06:00:00Z", "2026-12-31T23:59:59Z", "2025-06-15T21:05:00Z",
        ].compactMap { try? Date($0, strategy: .iso8601) }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: zone) ?? .gmt
        #expect(Language.$rehearsed.withValue(.turkish) { moments.map { ChatListState.clockTime(of: $0, in: calendar) } } == turkish)
        #expect(Language.$rehearsed.withValue(.english) { moments.map { ChatListState.clockTime(of: $0, in: calendar) } }.map { $0.replacing("\u{202F}", with: " ") } == english)
    }
}
