import Foundation

/// A sentence with everything that speaks of a time taken out of it. Where it stood, a sign is left, so that whoever reads the rest can
/// tell what stood before it and what after it: in "send the Friday report" nothing says when.
struct EnglishSentence {
    static let time = "@"

    let moment: Moment
    /// The words that are left, with one sign for each stretch of time words.
    let words: [EnglishWord]
    /// The places of the signs whose first word was "for": "a table for Friday" says what the table is for.
    let forTimes: Set<Int>

    var text: String { words.map(\.plain).joined(separator: " ") }

    func said(_ places: Range<Int>) -> String { words[places].map(\.said).joined(separator: " ") }
}

/// Finds everything in a sentence that speaks of a time. What an hour without am or pm means is for `Moment` to say, as in Turkish.
struct EnglishTime {
    let now: Date
    let calendar: Calendar

    private static let weekdays = ["sunday": 1, "monday": 2, "tuesday": 3, "wednesday": 4, "thursday": 5, "friday": 6, "saturday": 7]
    private static let months = [
        "january": 1, "february": 2, "march": 3, "april": 4, "may": 5, "june": 6, "july": 7, "august": 8, "september": 9, "october": 10, "november": 11, "december": 12,
        "jan": 1, "feb": 2, "aug": 8, "sept": 9, "oct": 10, "nov": 11, "dec": 12,
    ]
    private static let parts: [String: Moment.Part] = ["morning": .morning, "afternoon": .afternoon, "evening": .evening, "night": .night]
    private static let ordinals: [String: Int] = {
        let names = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth",
                     "sixteenth", "seventeenth", "eighteenth", "nineteenth", "twentieth"]
        var found = Dictionary(uniqueKeysWithValues: names.enumerated().map { ($1, $0 + 1) })
        for (index, name) in names.prefix(9).enumerated() { found["twenty \(name)"] = 21 + index }
        found["thirtieth"] = 30
        found["thirty first"] = 31
        return found
    }()

    /// "first", "twenty first" by its first word, "3rd"
    static func isOrdinal(_ word: String) -> Bool { ordinals[word] != nil || word == "twenty" || word == "thirty" }

    private struct Piece {
        var day: Date?
        var part: Moment.Part?
        var clock: Moment.Clock?
        var exact: Date?
        var days: Set<Int> = []
        var length: Int
        /// Said as "midnight" or "12 am", which with a day can be either end of it.
        var isMidnight = false
    }

    /// Nil if the sentence says two times of one kind, as somebody does who corrects himself, or one that nobody can mean.
    func read(_ all: [EnglishWord]) -> EnglishSentence? {
        let plain = all.map(\.plain)
        // only there is a bare number before "tonight" or "morning" surely a time: "buy 2 tomorrow" is not
        let isForAlarm = plain.contains("alarm") || plain.contains("wake")
        var moment = Moment(), left: [EnglishWord] = [], forTimes: Set<Int> = []
        var at = 0, isMidnight = false
        while at < all.count {
            guard let piece = piece(at, plain) ?? (isForAlarm ? bare(at, plain) : nil) else {
                left.append(all[at])
                at += 1
                continue
            }
            if let day = piece.day {
                guard moment.day == nil else { return nil }
                moment.day = day
            }
            if let part = piece.part {
                guard moment.part == nil || moment.part == part else { return nil }
                moment.part = part
            }
            if let clock = piece.clock {
                guard moment.clock == nil else { return nil }
                moment.clock = clock
            }
            if let exact = piece.exact {
                guard moment.exact == nil else { return nil }
                moment.exact = exact
            }
            if !piece.days.isEmpty {
                guard moment.days.isEmpty else { return nil }
                moment.days = piece.days
            }
            isMidnight = isMidnight || piece.isMidnight
            if left.last?.plain != EnglishSentence.time {
                if plain[at] == "for" { forTimes.insert(left.count) }
                left.append(EnglishWord(said: EnglishSentence.time, plain: EnglishSentence.time))
            }
            at += piece.length
        }
        if moment.exact != nil, moment != Moment(exact: moment.exact) { return nil }
        if moment.day != nil, !moment.days.isEmpty { return nil }
        if isMidnight, moment.day != nil { return nil }
        // "tonight at 6" is in the evening, while "6 at night" may be either end of it
        if moment.part == .night, plain.contains("tonight"), let clock = moment.clock, !clock.isCertain, (5...6).contains(clock.hour) { moment.part = .evening }
        guard fits(moment) else { return nil }
        return EnglishSentence(moment: moment, words: left, forTimes: forTimes)
    }

    /// Whether the hour and the part of the day can both be meant.
    private func fits(_ moment: Moment) -> Bool {
        guard let part = moment.part, let clock = moment.clock else { return true }
        if clock.isCertain {
            switch part {
            case .morning: return clock.hour < 12
            case .noon: return clock.hour == 12
            case .afternoon: return (12...17).contains(clock.hour)
            case .evening: return (17...23).contains(clock.hour)
            case .night: return clock.hour >= 18 || clock.hour <= 5
            }
        }
        // "12 in the morning" is noon to one and midnight to another, and "tonight at 6" is not six in the morning
        switch part {
        case .morning: return clock.hour < 12
        case .night: return !(5...6).contains(clock.hour)
        case .noon, .afternoon, .evening: return true
        }
    }

    private func piece(_ at: Int, _ words: [String]) -> Piece? {
        relative(at, words) ?? repeated(at, words) ?? day(at, words) ?? part(at, words) ?? clock(at, words)
    }

    private func word(_ at: Int, _ words: [String]) -> String { words.indices.contains(at) ? words[at] : "" }

    /// "tomorrow nine morning", "8 tonight"
    private func bare(_ at: Int, _ words: [String]) -> Piece? {
        guard let hour = EnglishNumber.small(at, words), (1...12).contains(hour.value) else { return nil }
        let next = word(at + hour.length, words)
        let clock = Moment.Clock(hour: hour.value, minute: 0)
        if let part = Self.parts[next] { return Piece(part: part, clock: clock, length: hour.length + 1) }
        return ["today", "tonight", "tomorrow"].contains(next) ? Piece(clock: clock, length: hour.length) : nil
    }

    // MARK: lengths

    private static let units = ["second": 1, "seconds": 1, "sec": 1, "secs": 1, "minute": 60, "minutes": 60, "min": 60, "mins": 60, "hour": 3600, "hours": 3600, "hr": 3600, "hrs": 3600]
    private static let longUnits = units.merging(["day": 86400, "days": 86400, "week": 604800, "weeks": 604800]) { one, _ in one }

    /// "ten minutes", "an hour and a half", "two and a half minutes", "1 hour 15 minutes". The bigger unit first.
    static func duration(_ start: Int, _ words: [String]) -> (seconds: Int, length: Int)? {
        var at = start, total = 0, smallest = Int.max
        while let next = single(at, words, units), next.size < smallest {
            total += next.seconds
            smallest = next.size
            at += next.length
            if words.indices.contains(at + 1), words[at] == "and", single(at + 1, words, units).map({ $0.size < smallest }) == true { at += 1 }
        }
        // "two minutes thirty", at the very end: the smaller unit goes without its name
        if total > 0, smallest > 1, let rest = EnglishNumber.small(at, words), (10...59).contains(rest.value), at + rest.length == words.count {
            total += rest.value * smallest / 60
            at += rest.length
        }
        return total > 0 ? (total, at - start) : nil
    }

    /// One amount of one unit, with its half or quarter.
    private static func single(_ start: Int, _ words: [String], _ sizes: [String: Int]) -> (seconds: Int, size: Int, length: Int)? {
        let word = { (index: Int) in words.indices.contains(index) ? words[index] : "" }
        let fraction = { (name: String) in ["half": 0.5, "quarter": 0.25][name] }
        var at = start, amount: Double
        if word(at) == "half", ["a", "an"].contains(word(at + 1)), let size = sizes[word(at + 2)] {
            return (size / 2, size, 3)
        }
        if ["a", "an"].contains(word(at)), word(at + 1) == "quarter", word(at + 2) == "of", ["a", "an"].contains(word(at + 3)), let size = sizes[word(at + 4)] {
            return (size / 4, size, 5)
        }
        if word(at) == "three", word(at + 1) == "quarters", word(at + 2) == "of", ["a", "an"].contains(word(at + 3)), let size = sizes[word(at + 4)] {
            return (size * 3 / 4, size, 5)
        }
        if ["a", "an"].contains(word(at)) {
            amount = 1
            at += 1
        } else if word(at).first?.isNumber == true, word(at).wholeMatch(of: /\d+\.\d+/) != nil, let value = Double(word(at)) {
            amount = value
            at += 1
        } else if let number = EnglishNumber.small(at, words) {
            amount = Double(number.value)
            at += number.length
        } else {
            return nil
        }
        if word(at) == "and", word(at + 1) == "a", let half = fraction(word(at + 2)), sizes[word(at + 3)] != nil {
            amount += half
            at += 3
        }
        guard let size = sizes[word(at)], amount <= Double(366 * 86400 / size) else { return nil }
        at += 1
        if word(at) == "and", word(at + 1) == "a", let half = fraction(word(at + 2)) {
            amount += half
            at += 3
        }
        return (Int(amount * Double(size)), size, at - start)
    }

    /// "in ten minutes", "in half an hour", "two hours from now"
    private func relative(_ start: Int, _ words: [String]) -> Piece? {
        var at = start
        // "for in 20 minutes" was begun twice
        if word(at, words) == "for", word(at + 1, words) == "in" { at += 1 }
        let isIn = word(at, words) == "in"
        if isIn || word(at, words) == "for" { at += 1 }
        guard let found = Self.single(at, words, Self.longUnits) else { return nil }
        var seconds = found.seconds, end = at + found.length
        if let more = Self.single(word(end, words) == "and" ? end + 1 : end, words, Self.units), more.size < found.size {
            seconds += more.seconds
            end = (word(end, words) == "and" ? end + 1 : end) + more.length
        }
        let isFromNow = word(end, words) == "from" && word(end + 1, words) == "now"
        guard isFromNow || isIn else { return nil }
        if isFromNow { end += 2 }
        // a day is not always 24 hours long
        if seconds.isMultiple(of: 86400), let day = calendar.date(byAdding: .day, value: seconds / 86400, to: now) { return Piece(exact: day, length: end - start) }
        return Piece(exact: now.addingTimeInterval(TimeInterval(seconds)), length: end - start)
    }

    // MARK: days

    private static let weekdaysOnly: Set<Int> = [2, 3, 4, 5, 6]

    private func weekday(_ name: String) -> (day: Int, isPlural: Bool)? {
        if let day = Self.weekdays[name] { return (day, false) }
        if name.hasSuffix("s"), let day = Self.weekdays[String(name.dropLast())] { return (day, true) }
        return nil
    }

    /// "every day", "daily", "on weekdays", "at the weekend", "every monday and thursday", "on fridays"
    private func repeated(_ start: Int, _ words: [String]) -> Piece? {
        var at = start
        if ["on", "at", "for"].contains(word(at, words)) { at += 1 }
        // "for the weekend" may be this one only
        if word(at, words) == "the", ["weekend", "weekends"].contains(word(at + 1, words)), word(start, words) != "for" { return Piece(days: [1, 7], length: at + 2 - start) }
        switch word(at, words) {
        case "daily": return Piece(days: Set(1...7), length: at + 1 - start)
        case "weekdays": return Piece(days: Self.weekdaysOnly, length: at + 1 - start)
        case "weekends": return Piece(days: [1, 7], length: at + 1 - start)
        default: break
        }
        var isEvery = false
        if ["every", "each"].contains(word(at, words)) {
            isEvery = true
            at += 1
            let next = word(at, words)
            if next == "day" { return Piece(days: Set(1...7), length: at + 1 - start) }
            if next == "weekday" { return Piece(days: Self.weekdaysOnly, length: at + 1 - start) }
            if next == "weekend" { return Piece(days: [1, 7], length: at + 1 - start) }
            if let part = Self.parts[next] { return Piece(part: part, days: Set(1...7), length: at + 1 - start) }
        }
        var days: Set<Int> = [], isPlural = false
        while let next = weekday(word(at, words)) {
            days.insert(next.day)
            isPlural = isPlural || next.isPlural
            at += 1
            if word(at, words) == "and", weekday(word(at + 1, words)) != nil { at += 1 }
        }
        guard !days.isEmpty, isEvery || isPlural else { return nil }
        return Piece(days: days, length: at - start)
    }

    private func today() -> Date { calendar.startOfDay(for: now) }
    private func after(_ days: Int) -> Date? { calendar.date(byAdding: .day, value: days, to: today()) }

    /// "today", "tonight", "tomorrow morning", "on friday", "on the 3rd", "january 3rd". "next friday" is not read: it means two days.
    private func day(_ start: Int, _ words: [String]) -> Piece? {
        var at = start
        if ["for", "on"].contains(word(at, words)) { at += 1 }
        /// A part of the day right after it: "friday evening".
        func with(_ date: Date?, _ end: Int) -> Piece? {
            guard let date else { return nil }
            if let part = Self.parts[word(end, words)] { return Piece(day: date, part: part, length: end + 1 - start) }
            return Piece(day: date, length: end - start)
        }
        if word(at, words) == "the", word(at + 1, words) == "day", word(at + 2, words) == "after", word(at + 3, words) == "tomorrow" { return with(after(calendar.daysToTomorrow(now) + 1), at + 4) }
        switch word(at, words) {
        case "today", "todays": return with(today(), at + 1)
        case "tomorrow", "tomorrows": return with(after(calendar.daysToTomorrow(now)), at + 1)
        case "tonight", "tonights": return Piece(day: today(), part: .night, length: at + 1 - start)
        case "this":
            let next = word(at + 1, words)
            if let part = Self.parts[next] { return part == .night ? nil : Piece(day: today(), part: part, length: at + 2 - start) }
            if Self.weekdays[next] != nil { at += 1 }
        default: break
        }
        if let found = holiday(at, words), at > start || found.end == words.count { return with(found.date, found.end) }
        if let wanted = Self.weekdays[word(at, words)], !["next", "last"].contains(word(at - 1, words)) {
            let date = after((wanted - calendar.component(.weekday, from: now) + 7) % 7)
            // "tuesday the twenty ninth" is one day, said twice
            if word(at + 1, words) == "the", let number = dayNumber(at + 2, words), number.isOrdinal, date.map({ calendar.component(.day, from: $0) }) == number.value {
                return with(date, at + 2 + number.length)
            }
            return with(date, at + 1)
        }
        return date(at, words).flatMap { with($0.date, $0.end) }
    }

    private static let holidays: [(said: [String], month: Int, day: Int)] = [
        (["christmas", "eve"], 12, 24), (["christmas", "day"], 12, 25), (["christmas"], 12, 25), (["boxing", "day"], 12, 26), (["new", "years", "eve"], 12, 31), (["new", "years", "day"], 1, 1),
        (["halloween"], 10, 31), (["valentines", "day"], 2, 14),
    ]

    /// A day of the year that has a name. Only after "on" or "for", or at the end: "a halloween party" says what kind.
    private func holiday(_ at: Int, _ words: [String]) -> (date: Date, end: Int)? {
        guard let found = Self.holidays.first(where: { words[min(at, words.count)...].starts(with: $0.said) }), let date = next(day: found.day, month: found.month) else { return nil }
        return (date, at + found.said.count)
    }

    /// A number of a day of a month: "3rd", "third", "twenty first", "3".
    private func dayNumber(_ at: Int, _ words: [String]) -> (value: Int, length: Int, isOrdinal: Bool)? {
        if word(at, words).first?.isNumber == true, let found = word(at, words).wholeMatch(of: /(\d{1,2})(st|nd|rd|th)/), let value = Int(found.1) { return (value, 1, true) }
        if let value = Self.ordinals["\(word(at, words)) \(word(at + 1, words))"] { return (value, 2, true) }
        if let value = Self.ordinals[word(at, words)] { return (value, 1, true) }
        return EnglishNumber.small(at, words).map { ($0.value, $0.length, false) }
    }

    /// "january 3rd", "the 3rd of january", "3 january", "the 3rd"
    private func date(_ start: Int, _ words: [String]) -> (date: Date, end: Int)? {
        var at = start
        if let month = Self.months[word(at, words)] {
            at += 1
            if word(at, words) == "the" { at += 1 }
            guard let day = dayNumber(at, words), let date = next(day: day.value, month: month) else { return nil }
            return (date, at + day.length)
        }
        let hasThe = word(at, words) == "the"
        if hasThe { at += 1 }
        guard let day = dayNumber(at, words), (1...31).contains(day.value) else { return nil }
        at += day.length
        let of = word(at, words) == "of" ? 1 : 0
        if let month = Self.months[word(at + of, words)] {
            return next(day: day.value, month: month).map { ($0, at + of + 1) }
        }
        // "the 3rd" alone is of this month, and one that has gone by is left to the model
        guard hasThe, day.isOrdinal else { return nil }
        let parts = DateComponents(year: calendar.component(.year, from: now), month: calendar.component(.month, from: now), day: day.value)
        guard let date = calendar.date(from: parts), calendar.component(.day, from: date) == day.value, date >= today() else { return nil }
        return (date, at)
    }

    private func next(day: Int, month: Int) -> Date? {
        var parts = DateComponents(year: calendar.component(.year, from: now), month: month, day: day)
        guard let thisYear = calendar.date(from: parts), calendar.component(.month, from: thisYear) == month else { return nil }
        if thisYear >= today() { return thisYear }
        parts.year = calendar.component(.year, from: now) + 1
        return calendar.date(from: parts).flatMap { calendar.component(.month, from: $0) == month ? $0 : nil }
    }

    // MARK: parts and clocks

    private func part(_ at: Int, _ words: [String]) -> Piece? {
        if word(at, words) == "in", word(at + 1, words) == "the", let part = Self.parts[word(at + 2, words)] { return Piece(part: part, length: 3) }
        if word(at, words) == "in", let part = Self.parts[word(at + 1, words)] { return Piece(part: part, length: 2) }
        // "half past five morning tomorrow"
        if let part = Self.parts[word(at, words)], ["today", "tomorrow"].contains(word(at + 1, words)) { return Piece(part: part, length: 1) }
        if word(at, words) == "at", word(at + 1, words) == "night" { return Piece(part: .night, length: 2) }
        return nil
    }

    private func clock(_ start: Int, _ words: [String]) -> Piece? {
        var at = start
        let hasAt = ["at", "for"].contains(word(at, words))
        if hasAt { at += 1 }
        let named = ["noon": 12, "midday": 12, "midnight": 0]
        if word(at, words) == "12", ["noon", "midnight"].contains(word(at + 1, words)) { at += 1 }
        if let hour = named[word(at, words)] {
            return Piece(clock: .init(hour: hour, minute: 0, isCertain: true), length: at + 1 - start, isMidnight: hour == 0)
        }
        if let found = spoken(at, words) { return finished(found.hour, found.minute, found.end, start, words, isSpoken: true) }
        if word(at, words).first?.isNumber == true, let found = word(at, words).wholeMatch(of: /(\d{1,2})[:.](\d{2})/), let hour = Int(found.1), let minute = Int(found.2) {
            return finished(hour, minute, at + 1, start, words, isSpoken: false, isCertain: found.1.hasPrefix("0"))
        }
        guard let hour = EnglishNumber.small(at, words), (0...23).contains(hour.value) else { return nil }
        var end = at + hour.length, minute = 0, isTime = false
        // "7 30", "seven thirty", "seven oh five"
        if ["oh", "o", "0"].contains(word(end, words)), let after = EnglishNumber.small(end + 1, words), (1...9).contains(after.value) {
            (minute, end, isTime) = (after.value, end + 1 + after.length, true)
        } else if let after = EnglishNumber.small(end, words), (10...59).contains(after.value) || word(end, words) == "00", Self.units[word(end + after.length, words)] == nil {
            (minute, end, isTime) = (after.value, end + after.length, true)
        }
        let marker = word(end, words)
        let isMarked = ["am", "pm", "oclock"].contains(marker)
        // "the 7 alarm": a number right before the word can only be its time
        let isBeforeAlarm = word(end, words) == "alarm" && word(at, words) != "one"
        // a number of something is no time: "for 5 minutes", "for 2 people"
        guard isMarked || hasAt || isBeforeAlarm || isTime && (hasAt || hour.value <= 12 && word(at, words).allSatisfy(\.isNumber)) else { return nil }
        if !isMarked, !isTime, Self.longUnits[word(end, words)] != nil || ["percent", "people", "persons", "of"].contains(word(end, words)) { return nil }
        return finished(hour.value, minute, end, start, words, isSpoken: false)
    }

    /// "half past six", "quarter to eight", "ten past nine", "half seven"
    private func spoken(_ start: Int, _ words: [String]) -> (hour: Int, minute: Int, end: Int)? {
        var at = start
        if word(at, words) == "a", word(at + 1, words) == "quarter" { at += 1 }
        let minutes: (value: Int, length: Int)
        switch word(at, words) {
        case "half": minutes = (30, 1)
        case "quarter": minutes = (15, 1)
        default:
            guard let found = EnglishNumber.small(at, words), (1...59).contains(found.value) else { return nil }
            minutes = found
        }
        var next = at + minutes.length
        let saysMinutes = ["minute", "minutes"].contains(word(next, words))
        if saysMinutes { next += 1 }
        let direction = word(next, words)
        // "from 12 to 1" are two times, and no clock says twelve minutes to one without the word
        let isRange = ["from", "between"].contains(word(start - 1, words)) || !minutes.value.isMultiple(of: 5) && !saysMinutes
        if direction == "past" || direction == "to" && !isRange, let hour = EnglishNumber.small(next + 1, words), (1...23).contains(hour.value) {
            let end = next + 1 + hour.length
            if direction == "past" { return (hour.value, minutes.value, end) }
            return (hour.value == 1 ? 12 : hour.value - 1, 60 - minutes.value, end)
        }
        // the British "half seven" is half past seven
        if word(at, words) == "half", let hour = EnglishNumber.small(at + 1, words), (1...12).contains(hour.value) { return (hour.value, 30, at + 1 + hour.length) }
        return nil
    }

    /// The am or pm that may follow, and the clock that all of it makes.
    private func finished(_ hour: Int, _ minute: Int, _ end: Int, _ start: Int, _ words: [String], isSpoken: Bool, isCertain: Bool = false) -> Piece? {
        var at = end, hour = hour, isCertain = isCertain
        if word(at, words) == "oclock" { at += 1 }
        var marker = word(at, words)
        if ["a", "p"].contains(marker), word(at + 1, words) == "m" {
            marker += "m"
            at += 1
        }
        var isMidnight = false
        if marker == "am" || marker == "pm" {
            guard (1...12).contains(hour) else { return nil }
            isMidnight = marker == "am" && hour == 12 && minute == 0
            hour = hour % 12 + (marker == "pm" ? 12 : 0)
            isCertain = true
            at += 1
        }
        guard (0...23).contains(hour), (0...59).contains(minute) else { return nil }
        return Piece(clock: .init(hour: hour, minute: minute, isCertain: isCertain, spoken: isSpoken), length: at - start, isMidnight: isMidnight)
    }
}
