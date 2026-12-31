import Foundation

/// The time a sentence speaks of, as far as it says one.
struct Moment: Equatable {
    enum Part { case morning, noon, afternoon, evening, night }
    struct Clock: Equatable {
        let hour: Int
        let minute: Int
        /// Said as 06.45, which can only be the morning.
        var isCertain = false
        /// Said with "geçe" or "kala", as in "beşi yirmi geçe".
        var spoken = false
    }

    var day: Date?
    var part: Part?
    var clock: Clock?
    /// A point in time such as "in ten minutes", which leaves nothing open.
    var exact: Date?
    /// Days of the week it comes back on, 1 for Sunday.
    var days: Set<Int> = []

    var isEmpty: Bool { self == Moment() }
}

/// Finds everything in a sentence that speaks of a time.
struct TimeReader {
    let now: Date
    let calendar: Calendar

    private static let weekdays = ["pazar": 1, "pazartesi": 2, "sali": 3, "carsamba": 4, "persembe": 5, "cuma": 6, "cumartesi": 7]
    private static let months = ["ocak": 1, "subat": 2, "mart": 3, "nisan": 4, "mayis": 5, "haziran": 6, "temmuz": 7, "agustos": 8, "eylul": 9, "ekim": 10, "kasim": 11, "aralik": 12]
    private static let parts: [String: Moment.Part] = [
        "sabah": .morning, "sabahi": .morning, "sabahleyin": .morning, "ogle": .noon, "oglen": .noon, "ogleyin": .noon,
        "aksam": .evening, "aksami": .evening, "aksamleyin": .evening, "gece": .night, "gecesi": .night,
    ]

    /// A word for the part of the day, as in "sabah" or "akşam".
    static func isPart(_ plain: String) -> Bool { parts[plain] != nil }

    /// Endings that make a number a time: at, to.
    private static let atOrTo: Set<String> = ["de", "da", "te", "ta", "ye", "ya", "e", "a"]

    /// "Hazirana" and "cumaya" as the month and the day they speak of, for a question that is about nothing but a day.
    static func withoutTo(_ word: Word) -> Word {
        guard word.ending == nil, weekdays[word.plain] == nil, months[word.plain] == nil else { return word }
        let bare = ["ya", "ye", "a", "e"].lazy.map { word.plain.hasSuffix($0) ? String(word.plain.dropLast($0.count)) : "" }.first { weekdays[$0] != nil || months[$0] != nil }
        return bare.map { Word(said: word.said, plain: $0, ending: nil) } ?? word
    }

    /// The time, and the words that are not about it. Nil if the sentence says more than one, as somebody does who corrects himself.
    func read(_ all: [Word]) -> (moment: Moment, rest: [Word])? {
        var moment = Moment()
        var rest: [Word] = []
        var at = 0
        while at < all.count {
            if let (exact, length) = relative(at, in: all) {
                guard moment.exact == nil else { return nil }
                moment.exact = exact
                at += length
            } else if let (days, part, length) = repeated(at, in: all) {
                if moment.days.isEmpty {
                    moment.days = days
                } else {
                    moment.days.formIntersection(days)
                    guard !moment.days.isEmpty else { return nil }
                }
                // "her sabah her akşam" are two alarms
                guard part == nil || moment.part == nil || moment.part == part else { return nil }
                moment.part = part ?? moment.part
                at += length
            } else if let (day, length) = day(at, in: all) {
                guard moment.day == nil else { return nil }
                moment.day = day
                at += length
            } else if let (part, length) = part(at, in: all) {
                // Right after a clock a part word starts the title only in a compound noun: "13'te öğle randevusu" stays.
                // "8'de akşam toplantı" sets the evening and leaves the title as "Toplantı".
                if moment.clock != nil, at + length < all.count {
                    let isTitle = Self.isCompound(all[at + length].plain)
                    // "yedide sabah akşam" are two alarms
                    guard isTitle || moment.part == nil || moment.part == part else { return nil }
                    if moment.part == nil { moment.part = part }
                    if isTitle { rest.append(contentsOf: all[at..<(at + length)]) }
                } else {
                    guard moment.part == nil else { return nil }
                    moment.part = part
                }
                at += length
            } else if let (clock, length) = clock(at, in: all, hasPart: moment.part != nil) {
                guard moment.clock == nil else { return nil }
                moment.clock = clock
                at += length
            } else {
                rest.append(all[at])
                at += 1
            }
        }
        if moment.exact != nil, moment != Moment(exact: moment.exact) { return nil }
        // "her gün cuma raporu": one of the two is no time
        if moment.day != nil, !moment.days.isEmpty { return nil }
        return (moment, rest)
    }

    // MARK: the pieces

    /// "on dakika sonra", "yarım saat sonra", "bir buçuk saat sonra", "iki gün sonra"
    private func relative(_ start: Int, in all: [Word]) -> (Date, Int)? {
        guard let (seconds, length) = duration(start, in: all, unitEnding: ""), ["sonra", "sonraya"].contains(plainWord(start + length, all)) else { return nil }
        // a day is not always 24 hours long
        if plainWord(start + length - 1, all) == "gun", seconds.isMultiple(of: 86400), let day = calendar.date(byAdding: .day, value: seconds / 86400, to: now) { return (day, length + 1) }
        return (now.addingTimeInterval(TimeInterval(seconds)), length + 1)
    }

    /// A length of time such as "on dakika". `unitEnding` is what the unit has to end with, "lik" in "on dakikalık".
    func duration(_ start: Int, in all: [Word], unitEnding: String) -> (seconds: Int, length: Int)? {
        var at = start
        var amount: Double
        if plainWord(at, all) == "yarim" {
            amount = 0.5
            at += 1
        } else {
            guard let number = Number.at(at, in: all), number.ending == nil else { return nil }
            amount = Double(number.value)
            at += number.length
            if plainWord(at, all) == "bucuk" {
                amount += 0.5
                at += 1
            }
        }
        let units = ["saniye": 1, "sn": 1, "dakika": 60, "dakka": 60, "dk": 60, "saat": 3600, "gun": 86400]
        guard var unit = plainWord(at, all) else { return nil }
        if !unitEnding.isEmpty {
            let ending = all[at].ending ?? ""
            if ending != unitEnding {
                guard unit.hasSuffix(unitEnding) else { return nil }
                unit = String(unit.dropLast(unitEnding.count))
            }
        }
        guard let size = units[unit] else { return nil }
        // longer than a year is left to the model; the limit also keeps the multiplication from overflowing
        guard amount <= Double(366 * 86400 / size) else { return nil }
        return (Int(amount * Double(size)), at + 1 - start)
    }

    /// A weekday, also in its plural form: "salıları", "perşembeleri".
    private func weekdayToken(_ word: String?) -> (day: Int, isPlural: Bool)? {
        guard let word else { return nil }
        if let day = Self.weekdays[word] { return (day, false) }
        for ending in ["lari", "leri", "lar", "ler"] where word.hasSuffix(ending) {
            if let day = Self.weekdays[String(word.dropLast(ending.count))] { return (day, true) }
        }
        return nil
    }

    /// "her gün", "her sabah", "hafta içi", "her cuma", "salı günleri", "pazartesi çarşamba cuma", "her cumartesi ve pazar"
    private func repeated(_ start: Int, in all: [Word]) -> (Set<Int>, Moment.Part?, Int)? {
        let first = plainWord(start, all), second = plainWord(start + 1, all), third = plainWord(start + 2, all)
        if let first, let firstDay = weekdayToken(first) {
            if second == "gunleri" { return ([firstDay.day], nil, 2) }
            var (days, at) = chain([firstDay.day], from: start + 1, in: all)
            if at > start + 1 || firstDay.isPlural {
                if plainWord(at, all) == "gunleri" { at += 1 }
                return (days, nil, at - start)
            }
            return nil
        }
        if first == "hafta", let second, ["ici", "sonu", "sonlari"].contains(second) {
            let days: Set<Int> = second == "ici" ? [2, 3, 4, 5, 6] : [1, 7]
            return (days, nil, third == "her" && plainWord(start + 3, all) == "gun" ? 4 : 2)
        }
        guard first == "her", let second else { return nil }
        if second == "gun" { return (Set(1...7), nil, 2) }
        if let part = Self.parts[second] { return (Set(1...7), part, 2) }
        if let firstDay = weekdayToken(second) {
            var at = start + 2
            if plainWord(at, all) == "gunu" { at += 1 }
            let (days, end) = chain([firstDay.day], from: at, in: all)
            at = end
            if plainWord(at, all) == "gunleri" { at += 1 }
            return (days, nil, at - start)
        }
        return nil
    }

    /// Further weekdays after the first, with or without "ve" between them, until something else is said.
    private func chain(_ days: Set<Int>, from start: Int, in all: [Word]) -> (Set<Int>, Int) {
        var days = days, at = start
        while at < all.count {
            let word = plainWord(at, all)
            if word == "ve", let next = weekdayToken(plainWord(at + 1, all)) {
                days.insert(next.day)
                at += 2
                continue
            }
            if let next = weekdayToken(word) {
                days.insert(next.day)
                at += 1
                continue
            }
            break
        }
        return (days, at)
    }

    /// "bugün", "yarın", "öbür gün", "cuma günü", "haftaya salı", "15 Ocak"
    private func day(_ start: Int, in all: [Word]) -> (Date, Int)? {
        let today = calendar.startOfDay(for: now)
        func after(_ days: Int) -> Date? { calendar.date(byAdding: .day, value: days, to: today) }
        let tomorrow = calendar.daysToTomorrow(now)
        guard let first = plainWord(start, all) else { return nil }
        let second = plainWord(start + 1, all)
        switch first {
        case "bugun", "bugunun": return after(0).map { ($0, 1) }
        case "yarin": return after(tomorrow).map { ($0, 1) }
        case "ertesi" where second == "gun": return after(tomorrow).map { ($0, 2) }
        case "yarindan" where second == "sonra": return after(tomorrow + 1).map { ($0, 2) }
        case "obur" where second == "gun": return after(tomorrow + 1).map { ($0, 2) }
        case "haftaya":
            if second == "bugun" { return after(7).map { ($0, 2) } }
            guard let second, let weekday = Self.weekdays[second] else { return nil }
            // the day in the week after this one, which begins on Monday
            let current = (calendar.component(.weekday, from: today) + 5) % 7
            let length = plainWord(start + 2, all) == "gunu" ? 3 : 2
            return after(7 - current + (weekday + 5) % 7).map { ($0, length) }
        default: break
        }
        if first == "ayin", let number = Number.at(start + 1, in: all), (1...31).contains(number.value),
           let ending = number.ending, ["unda", "unde", "sinda", "sinde", "inde", "nda", "nde"].contains(ending) {
            let year = calendar.component(.year, from: today), month = calendar.component(.month, from: today)
            let parts = DateComponents(year: year, month: month, day: number.value)
            guard let thisMonth = calendar.date(from: parts), calendar.component(.day, from: thisMonth) == number.value else { return nil }
            // a day of this month that has gone by is left to the model
            guard thisMonth >= today else { return nil }
            return (thisMonth, number.length + 1)
        }
        if let weekday = Self.weekdays[first] {
            let current = calendar.component(.weekday, from: today)
            return after((weekday - current + 7) % 7).map { ($0, second == "gunu" ? 2 : 1) }
        }
        if let number = Number.at(start, in: all), number.ending == nil, (1...31).contains(number.value), let name = plainWord(start + number.length, all) {
            let month = Self.months[name] ?? ["ta", "te", "da", "de"].lazy.compactMap { name.hasSuffix($0) ? Self.months[String(name.dropLast($0.count))] : nil }.first
            guard let month else { return nil }
            var date = DateComponents(year: calendar.component(.year, from: today), month: month, day: number.value)
            guard let thisYear = calendar.date(from: date), calendar.component(.day, from: thisYear) == number.value else { return nil }
            if thisYear < today { date.year = calendar.component(.year, from: today) + 1 }
            // 29 February asked for after February of a leap year has no date the next year; the model reads it, not 1 March
            guard let final = calendar.date(from: date), calendar.component(.day, from: final) == number.value,
                  calendar.component(.month, from: final) == month else { return nil }
            return (final, number.length + 1)
        }
        return nil
    }

    private func part(_ start: Int, in all: [Word]) -> (Moment.Part, Int)? {
        if plainWord(start, all) == "ogleden", plainWord(start + 1, all) == "sonra" { return (.afternoon, 2) }
        // "bu akşam" is today's; the day follows from the clock
        if plainWord(start, all) == "bu", let part = plainWord(start + 1, all).flatMap({ Self.parts[$0] }) { return (part, 2) }
        return plainWord(start, all).flatMap { Self.parts[$0] }.map { ($0, 1) }
    }

    /// A noun with a third-person possessive suffix makes a compound with the part word: "yemeği", "toplantısı", "randevusu".
    /// Bare words that end in i/u and stay time words are left out: "akşam toplantı", "akşam kahvaltı".
    private static func isCompound(_ plain: String) -> Bool {
        let bare: Set<String> = ["toplanti", "parti", "kahvalti", "randevu", "menu", "beni", "alarmi"]
        return (plain.hasSuffix("i") || plain.hasSuffix("u")) && !bare.contains(plain)
    }

    /// "yediye", "saat 15.30'da", "sekiz buçukta", "dokuza çeyrek kala", "yediyi yirmi geçe"
    private func clock(_ start: Int, in all: [Word], hasPart: Bool) -> (Moment.Clock, Int)? {
        let isNamed = plainWord(start, all) == "saat"
        let at = isNamed ? start + 1 : start
        guard at < all.count else { return nil }
        let digits = all[at].plain.split(whereSeparator: { ".:".contains($0) })
        if digits.count == 2, digits[1].count == 2, let hour = Int(digits[0]), let minute = Int(digits[1]) {
            return clock(hour, minute).map { (Moment.Clock(hour: $0.hour, minute: $0.minute, isCertain: digits[0].hasPrefix("0")), at + 1 - start) }
        }
        guard let number = Number.at(at, in: all) else { return nil }
        let next = at + number.length
        if let bucuk = plainWord(next, all), ["bucuk", "bucukta", "bucuka", "bucuga", "bucugu"].contains(bucuk), number.ending == nil {
            // "bir buçuk saat" is a length, not a time; "yedi buçuk alarmı" is a clock
            let beforeAlarm = plainWord(next + 1, all)?.hasPrefix("alarm") == true
            guard bucuk != "bucuk" || isNamed || hasPart || beforeAlarm else { return nil }
            return clock(number.value, 30).map { ($0, next + 1 - start) }
        }
        // "altı kırk beşe", "yedi on beşe": the hour and its minutes are both words
        if number.ending == nil, let minutes = Number.at(next, in: all), (1...59).contains(minutes.value) {
            let saidAsTime = minutes.ending.map(Self.atOrTo.contains) ?? (isNamed || hasPart)
            if saidAsTime, number.value < 24 {
                return clock(number.value, minutes.value).map { ($0, next + minutes.length - start) }
            }
        }
        if let ending = number.ending {
            let quarter = plainWord(next, all) == "ceyrek"
            let minutes = quarter ? Number.Match(value: 15, ending: nil, length: 1) : Number.at(next, in: all)
            if let minutes, minutes.ending == nil, let word = plainWord(next + minutes.length, all), (1...59).contains(minutes.value) {
                let length = next + minutes.length + 1 - start
                if ["gece", "geciyor"].contains(word) { return clock(number.value, minutes.value, spoken: true).map { ($0, length) } }
                if word == "kala" { return clock(number.value == 1 ? 12 : (number.value + 23) % 24, 60 - minutes.value, spoken: true).map { ($0, length) } }
            }
            if Self.atOrTo.contains(ending) { return clock(number.value, 0).map { ($0, next - start) } }
        }
        // "bir alarm" and "bi alarm" are articles, not one o'clock
        let isArticle = !isNamed && number.ending == nil && ["bir", "bi"].contains(plainWord(at, all) ?? "") && next < all.count
        return (isNamed || hasPart) && !isArticle ? clock(number.value, 0).map { ($0, next - start) } : nil
    }

    private func clock(_ hour: Int, _ minute: Int, spoken: Bool = false) -> Moment.Clock? {
        (0...23).contains(hour) && (0...59).contains(minute) ? .init(hour: hour, minute: minute, spoken: spoken) : nil
    }

    private func plainWord(_ at: Int, _ all: [Word]) -> String? { all.indices.contains(at) ? all[at].plain : nil }
}

extension Moment {
    /// What an hour such as "yedi" is said for, which decides between morning and evening when nothing else does.
    enum Purpose { case alarm, waking, appointment }

    /// The next point in time this can mean.
    func date(after now: Date, calendar: Calendar, for purpose: Purpose) -> Date? {
        if let exact { return exact }
        guard let clock else { return nil }
        let hours: [Int]
        switch (part, clock.hour) {
        case _ where clock.isCertain: hours = [clock.hour]
        case (_, 13...23), (_, 0): hours = [clock.hour]
        // "sabah bire çeyrek kala" is after midnight, "öğleden sonra bire çeyrek kala" after noon
        case (.morning, 12) where clock.spoken: hours = [0]
        case (.morning, _): hours = [clock.hour]
        case (.noon, 11), (.noon, 12): hours = [clock.hour]
        case (.afternoon, 12) where clock.spoken: hours = [12]
        // "akşam 12'de" is neither noon nor surely midnight; the model reads it
        case (.evening, 12) where !clock.spoken: return nil
        // "yedide öğle yemeği": nobody eats that late, so something else was meant or heard
        case (.noon, 4...10), (.afternoon, 8...12): return nil
        case (.noon, _), (.afternoon, _), (.evening, 1...11): hours = [clock.hour % 12 + 12]
        case (.night, 7...11): hours = [clock.hour + 12]
        case (.night, 12): hours = [0]
        case (.night, _): hours = [clock.hour]
        case (.evening, _): hours = [clock.hour]
        // "bire çeyrek kala": the next one, as with "bire"
        case (nil, 12) where clock.spoken && purpose != .appointment && day == nil && days.isEmpty: hours = [0, 12]
        case (nil, 12): hours = [12]
        case (nil, let hour):
            switch purpose {
            // a meeting at six, seven or eight without a part of day can be before work or after it
            case .appointment where hour == 6 || hour == 7 || hour == 8: return nil
            case .appointment: hours = [hour < 7 ? hour + 12 : hour]
            case .waking where hour >= 5: hours = [hour]
            // the next one, as a clock on the wall would show it
            case .alarm, .waking: hours = day == nil && days.isEmpty ? [hour, hour + 12] : [hour]
            }
        }
        let first = day ?? calendar.startOfDay(for: now)
        // a night that begins today ends tomorrow
        let nightShift = part == .night && (hours.first ?? 0) < 6 && day != nil ? 1 : 0
        let candidates = (day == nil ? [0, 1] : [nightShift]).flatMap { offset in
            hours.compactMap { hour in
                calendar.date(byAdding: .day, value: offset, to: first).flatMap { calendar.date(bySettingHour: hour, minute: clock.minute, second: 0, of: $0) }
            }
        }
        return candidates.filter { $0 > now && (days.isEmpty || days.contains(calendar.component(.weekday, from: $0))) }.min() ?? (days.isEmpty ? nil : next(hours[0], clock.minute, after: now, calendar: calendar))
    }

    private func next(_ hour: Int, _ minute: Int, after now: Date, calendar: Calendar) -> Date? {
        days.compactMap { calendar.nextDate(after: now, matching: DateComponents(hour: hour, minute: minute, weekday: $0), matchingPolicy: .nextTime) }.min()
    }
}

extension Calendar {
    /// How far away is what he calls tomorrow. Whoever is still up after midnight means the day that has begun already: "yarın sekize alarm kur" at half past twelve is for this
    /// morning, and set for the next one nothing would wake him.
    public func daysToTomorrow(_ now: Date) -> Int { component(.hour, from: now) < 4 ? 0 : 1 }
}
