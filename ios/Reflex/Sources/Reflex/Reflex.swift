import Foundation

/// Understands plain requests at once, without a model. It has to account for every word: a sentence that says anything
/// it does not know is left to somebody who understands more.
public struct Reflex: Sendable {
    private let calendar: Calendar

    public init(calendar: Calendar) { self.calendar = calendar }

    public func order(for sentence: String, now: Date) -> Order? {
        let said = Self.withoutAddress(words(in: sentence))
        let isQuestion = said.contains { ["misin", "misiniz", "musun", "musunuz"].contains($0.plain) }
        let all = said.filter { !Self.courtesies.contains($0.plain) }
        guard !all.isEmpty else { return nil }
        if let timer = timer(all, isQuestion: isQuestion, now: now) { return timer }
        if let silence = silence(all, isQuestion: isQuestion, now: now) { return silence }
        if let loudness = Loudness(all, isQuestion: isQuestion) { return .loudness(loudness) }
        if let answer = Sum.answer(to: sentence, all) ?? Measure.answer(to: all) { return .answer(answer) }
        if let exchange = Exchange(sentence, all) { return .exchange(exchange) }
        if let chance = Chance(all, isQuestion: isQuestion) { return .chance(chance) }
        let cleaned = Self.withoutCorrections(all)
        if let near = NearbyKinds.order(cleaned) { return .near(near) }
        if let distance = distance(cleaned, now: now) { return .answer(distance) }
        guard let (moment, rest) = TimeReader(now: now, calendar: calendar).read(cleaned) else { return nil }
        let request = Request(moment: moment, rest: rest.filter { !["bir", "bi"].contains($0.plain) }, isQuestion: isQuestion, now: now, calendar: calendar)
        return request.alarms ?? request.alarm ?? request.reminder ?? request.event ?? request.agenda ?? request.weather ?? request.fact ?? request.undo
    }

    /// "Yedideki alarmı sil", "yarınki 7 alarmını iptal et": the one at seven is the one that rings at seven.
    private func silence(_ words: [Word], isQuestion: Bool, now: Date) -> Order? {
        let all = Self.withoutCorrections(words)
        guard all.contains(where: { $0.plain.hasPrefix("alarm") || $0.plain.hasPrefix("sayac") || $0.plain.hasPrefix("zamanlayici") || $0.plain == "timer" }) else { return nil }
        let days = ["yarinki": "yarin", "bugunku": "bugun", "sabahki": "sabah", "aksamki": "aksam", "geceki": "gece"]
        let bare = all.map { word in
            if let day = days[word.plain] { return Word(said: word.said, plain: day, ending: nil) }
            // 7'deki, yedideki
            if let ending = word.ending, ["deki", "daki", "teki", "taki"].contains(ending) { return Word(said: word.said, plain: word.plain, ending: String(ending.dropLast(2))) }
            let isAt = word.ending == nil && ["deki", "daki", "teki", "taki"].contains { word.plain.hasSuffix($0) }
            return isAt ? Word(said: word.said, plain: String(word.plain.dropLast(2)), ending: nil) : word
        }
        guard let (moment, rest) = TimeReader(now: now, calendar: calendar).read(bare) else { return nil }
        let remaining = rest.filter { !["bir", "bi"].contains($0.plain) }
        if let order = Request(moment: moment, rest: remaining, isQuestion: isQuestion, now: now, calendar: calendar).silence { return order }
        return nil
    }

    /// What people call somebody they ask for something. In the middle of a sentence it may be what it is about.
    private static let addresses: Set<String> = [
        "kral", "kralim", "reis", "patron", "sef", "usta", "kardes", "kardesim", "dostum", "arkadasim", "moruk", "aga", "birader", "bro", "lan", "ulan", "be", "baba", "haci", "guzelim", "askim", "hayatim", "robot", "asistan",
    ]

    private static func withoutAddress(_ words: [Word]) -> [Word] {
        let isAddress = { (word: Word) in word.ending == nil && addresses.contains(word.plain) }
        let rest = words.drop(while: isAddress)
        let end = rest.lastIndex { !isAddress($0) }
        // whoever says nothing else means it
        return end.map { Array(rest[rest.startIndex...$0]) } ?? words
    }

    /// Say nothing about what is wanted.
    private static let courtesies: Set<String> = [
        "lutfen", "bana", "hadi", "hemen", "simdi", "acaba", "freefall", "hey", "misin", "misiniz", "musun", "musunuz", "benim", "tam",
        "e", "ee", "eee", "i", "ii", "iii", "hmm", "sey", "ya", "kanka", "abi", "abla", "hocam", "canim", "tatlim",
    ]

    private static let numberWords: Set<String> = ["sifir", "bir", "iki", "uc", "dort", "dord", "bes", "alti", "yedi", "sekiz", "dokuz", "on", "yirmi", "otuz", "kirk", "elli", "altmis", "yetmis", "seksen", "doksan", "yuz", "bin", "bucuk"]

    /// Fillers and corrections: "pardon", a leading "yok yok", and "X değil Y" leaves only Y.
    private static func withoutCorrections(_ words: [Word]) -> [Word] {
        var cleaned = words.filter { $0.plain != "pardon" }
        while cleaned.first?.plain == "yok" { cleaned.removeFirst() }
        var kept: [Word] = []
        var at = 0
        while at < cleaned.count {
            let word = cleaned[at]
            if word.plain == "degil", at + 1 < cleaned.count, !["mi", "mu"].contains(cleaned[at + 1].plain) {
                let isNumber = { (word: Word) in Int(word.plain) != nil || numberWords.contains(word.plain) }
                let dropped = kept.count >= 2 && isNumber(kept[kept.count - 2]) && isNumber(kept[kept.count - 1]) ? 2 : 1
                // an alarm hour corrected from another hour, with no day or part said, stays with the model
                let isAlarmHour = cleaned.contains { $0.plain == "alarm" } && kept.last.map(isNumber) == true
                if !isAlarmHour { kept.removeLast(min(dropped, kept.count)) }
                else { kept.append(word) }
                at += 1
                continue
            }
            kept.append(word)
            at += 1
        }
        return kept
    }

    /// "15 Haziran'a kaç gün var", "yılbaşına kaç hafta kaldı", "29 Mayıs hangi gün", "100 gün sonra günlerden ne"
    private func distance(_ all: [Word], now: Date) -> String? {
        guard all.contains(where: { ["kac", "hangi", "gunlerden", "kaci", "gunu"].contains($0.plain) }) else { return nil }
        let feasts = ["yilbasi": (1, "ocak"), "yilbasina": (1, "ocak"), "yilbasinda": (1, "ocak"), "yilbasindan": (1, "ocak")]
        let named = all.flatMap { word in
            feasts[word.plain].map { [Word(said: "\($0.0)", plain: "\($0.0)", ending: nil), Word(said: $0.1, plain: $0.1, ending: nil)] } ?? [TimeReader.withoutTo(word)]
        }
        guard let (moment, rest) = TimeReader(now: now, calendar: calendar).read(named), let day = moment.day ?? moment.exact.map(calendar.startOfDay), moment == Moment(day: moment.day, exact: moment.exact) else { return nil }
        let turkish = Turkish(calendar: calendar)
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: day).day ?? 0
        let asked = rest.map(\.plain).filter { !["tam", "olarak", "daha", "su", "an"].contains($0) }
        switch asked {
        case ["kac", "gun", "var"], ["kac", "gun", "kaldi"], ["kac", "gun", "kalmis"], ["kac", "gun"], ["kac", "gun", "sonra"]:
            if days == 0 { return "\(turkish.date(day)): bugün." }
            return "\(turkish.date(day)): \(days) gün var."
        case ["kac", "hafta", "var"], ["kac", "hafta", "kaldi"], ["kac", "hafta", "kalmis"], ["kac", "hafta"]:
            if days == 0 { return "\(turkish.date(day)): bugün." }
            let parts = [(days / 7, "hafta"), (days % 7, "gün")].filter { $0.0 > 0 }.map { "\($0.0) \($0.1)" }
            return "\(turkish.date(day)): \(parts.joined(separator: " ")) var."
        case ["gunlerden", "ne"], ["hangi", "gun"], ["hangi", "gune", "geliyor"], ["hangi", "gune", "denk", "geliyor"], ["ne", "gunu"], ["gunlerden", "hangisi"], ["ayin", "kaci"]:
            // today is a fact of its own
            return days == 0 ? nil : "\(turkish.date(day))."
        default: return nil
        }
    }

    /// "on dakikalık zamanlayıcı kur", "zamanlayıcıyı bir saat yirmi dakikaya ayarla", "beş dakika say"
    private func timer(_ all: [Word], isQuestion: Bool, now: Date) -> Order? {
        let reader = TimeReader(now: now, calendar: calendar)
        var rest: [String] = []
        var seconds = 0
        var at = 0
        while at < all.count {
            let found = ["", "lik", "ya", "ye", "a", "e"].lazy.compactMap { reader.duration(at, in: all, unitEnding: $0) }.first
            if let found {
                seconds += found.seconds
                at += found.length
            } else {
                rest.append(all[at].plain)
                at += 1
            }
        }
        var isCountDown = false
        if rest.count >= 2, Array(rest.suffix(2)) == ["geri", "say"] {
            rest.removeLast(2)
            isCountDown = true
        }
        let nouns: Set<String> = ["zamanlayici", "zamanlayiciyi", "sayac", "sayaci", "timer", "geri", "sayim"]
        let wants = rest.filter { !nouns.contains($0) && !["bir", "bi"].contains($0) }
        guard seconds > 0, wants.count <= 1 else { return nil }
        let isNamed = rest.contains(where: nouns.contains)
        let isWanted = isCountDown && wants.isEmpty ? true : (wants.isEmpty ? isNamed : Verb.is(wants[0], among: isNamed ? ["kur", "baslat", "ayarla", "ac", "koy", "yap"] : ["say"], isQuestion: isQuestion))
        return isWanted ? .timer(seconds: seconds) : nil
    }
}

/// Requests end in many ways: kur, kursana, kuruver, kurar mısın. Without the question "kurar" only tells what somebody does.
enum Verb {
    private static let ordering = ["", "sana", "sene", "in", "un", "iver", "uver", "yiver", "yuver"]
    private static let asking = ["r", "ar", "er", "ir", "ur", "abilir", "ebilir", "yabilir", "yebilir"]

    static func `is`(_ word: String, among stems: [String], isQuestion: Bool) -> Bool {
        stems.contains { stem in (isQuestion ? ordering + asking : ordering).contains { word == stem + $0 } }
    }
}

private struct Request {
    let moment: Moment
    let rest: [Word]
    let isQuestion: Bool
    let now: Date
    let calendar: Calendar

    private var plain: [String] { rest.map(\.plain) }

    private func isVerb(_ word: Word, _ stems: [String]) -> Bool { Verb.is(word.plain, among: stems, isQuestion: isQuestion) }

    /// Nothing is said but these words, and at least one of `anchors` is.
    private func isOnly(_ anchors: Set<String>, with others: Set<String>) -> Bool {
        plain.contains(where: anchors.contains) && plain.allSatisfy { anchors.contains($0) || others.contains($0) }
    }

    var alarm: Order? {
        var left = rest
        // a part of the day right after the clock is kept for a title; an alarm has none
        left.removeAll { TimeReader.isPart($0.plain) }
        let wake = left.firstIndex { isVerb($0, ["uyandir", "kaldir"]) }
        let namedVerbs = ["kur", "ayarla", "koy", "ekle", "calsin", "olsun"]
        var labelWords: [Word]
        if let wake {
            left.remove(at: wake)
            guard let me = left.firstIndex(where: { $0.plain == "beni" }) else { return nil }
            left.remove(at: me)
            labelWords = left
        } else {
            guard let noun = left.firstIndex(where: { ["alarm", "alarmi", "alarmimi"].contains($0.plain) }) else { return nil }
            let after = Array(left[(noun + 1)...])
            var verbs = 0
            for word in after {
                guard isVerb(word, namedVerbs) else { return nil }
                verbs += 1
            }
            guard verbs <= 1 else { return nil }
            labelWords = Array(left[..<noun])
        }
        guard let label = Self.alarmLabel(labelWords), let date = moment.date(after: now, calendar: calendar, for: wake == nil ? .alarm : .waking) else { return nil }
        return .alarm(Order.Alarm(at: date, days: moment.days, label: title(label)))
    }

    /// "okul için alarm" or "okul alarmı": names for an alarm are short and explicit.
    private static func alarmLabel(_ words: [Word]) -> [Word]? {
        var left = words
        let hasFor = left.last?.plain == "icin"
        if hasFor { left.removeLast() }
        if left.isEmpty { return [] }
        if left.contains(where: { $0.plain == "icin" }) { return nil }
        if hasFor { return (1...3).contains(left.count) && isPlain(left) ? left : nil }
        return left.count == 1 && isPlain(left) ? left : nil
    }

    /// "14:00 alarmını sil", "bütün alarmları kapat", "sayaçların hepsini iptal et"
    var silence: Order? {
        var left = rest
        left.removeAll { TimeReader.isPart($0.plain) }
        guard let verb = left.lastIndex(where: { isVerb($0, ["sil", "kaldir", "kapat", "durdur", "sustur", "et", "ed", "temizle"]) }) else { return nil }
        // "iptal et", "iptal eder misin"
        let isHalf = isVerb(left.remove(at: verb), ["et", "ed"])
        if isHalf {
            guard let cancel = left.lastIndex(where: { $0.plain == "iptal" }) else { return nil }
            left.remove(at: cancel)
        }
        let raw = left
        let allWords: Set<String> = ["butun", "tum", "hepsini", "tumunu"]
        let isEvery = raw.contains { allWords.contains($0.plain) }
        // "adı ilaç olan alarmı sil": the name said between adı and olan
        if moment.isEmpty, raw.count >= 4, raw.first?.plain == "adi", raw[raw.count - 2].plain == "olan", raw.last?.plain.hasPrefix("alarm") == true {
            let name = Array(raw[1..<(raw.count - 2)])
            if (1...3).contains(name.count), Self.isPlain(name) {
                return .silence(.named(name.map(\.said).joined(separator: " ")))
            }
        }
        // A single timer is not all timers: only a plural or explicit all word means every timer.
        let timerSingular: Set<String> = ["sayac", "sayaci", "sayacimi", "zamanlayici", "zamanlayiciyi", "zamanlayicimi", "timer"]
        let timerPlural: Set<String> = ["sayaclar", "sayaclari", "sayaclarin", "sayaclarimi", "sayaclarini", "zamanlayicilar", "zamanlayicilari", "zamanlayicilarin", "zamanlayicilarimi", "timerlar", "timerlari"]
        if moment.isEmpty, let timer = raw.firstIndex(where: { timerSingular.contains($0.plain) || timerPlural.contains($0.plain) }) {
            let isPlural = timerPlural.contains(raw[timer].plain)
            let others = raw.enumerated().filter { $0.offset != timer }.map { $0.element.plain }
            let allowed = others.allSatisfy { allWords.contains($0) || ["kurulu", "kurdugun"].contains($0) }
            if (isPlural || isEvery), allowed { return .silence(.timers) }
            if !isPlural { return nil }
        }
        left = raw
        left.removeAll { allWords.contains($0.plain) || ["kurulu", "kurdugun"].contains($0.plain) }
        guard let noun = left.firstIndex(where: { ["alarm", "alarmi", "alarmini", "alarmimi", "alarmlari", "alarmlarimi", "alarmlarini"].contains($0.plain) }) else { return nil }
        let said = left[noun].plain
        let isMany = isEvery || said.hasPrefix("alarmlar")
        if isMany {
            let fillers: Set<String> = ["ne", "kadar", "varsa", "olan", "kac", "tane"]
            let leftovers = left.filter { !$0.plain.hasPrefix("alarm") && !fillers.contains($0.plain) }
            return leftovers.isEmpty && moment.isEmpty ? .silence(.everyAlarm) : nil
        }
        guard left[(noun + 1)...].isEmpty else { return nil }
        var before = Array(left[..<noun])
        // "7 alarmını": a bare number is no time anywhere else
        var moment = moment
        if moment.clock == nil, before.count == 1, let number = Number.at(0, in: before), number.ending == nil, number.value < 24 {
            moment.clock = .init(hour: number.value, minute: 0)
            before = []
        }
        // "okul alarmını": whether there is one the hands know
        if moment.isEmpty, said == "alarmini", (1...3).contains(before.count), Self.isPlain(before) {
            return .silence(.named(before.map(\.said).joined(separator: " ")))
        }
        guard before.isEmpty, moment.exact == nil, moment.days.isEmpty else { return nil }
        if moment.isEmpty { return .silence(.alarm(nil)) }
        guard let clock = moment.clock, let date = moment.date(after: now, calendar: calendar, for: .alarm) else { return nil }
        let isOpen = moment.part == nil && !clock.isCertain && clock.hour <= 12
        let hour = isOpen ? clock.hour : calendar.component(.hour, from: date)
        return .silence(.alarm(.init(hour: hour, minute: clock.minute, isOpen: isOpen, day: moment.day)))
    }

    /// "Hangi alarmlar kurulu", "alarmlarım neler"
    var alarms: Order? {
        let asking: Set<String> = ["ne", "neler", "nedir", "hangi", "kac", "tane", "kurulu", "var", "mi", "goster", "soyle", "oku", "su", "an", "kacta", "olan"]
        return moment.isEmpty && isOnly(["alarmlar", "alarmlarim", "alarmlarimi", "alarmim"], with: asking) && plain.count > 1 ? .alarms : nil
    }

    var reminder: Order? {
        // Only the owner's own task: a dative recipient alone, -masını or an imperative is somebody else's job.
        guard let verb = rest.firstIndex(where: { isVerb($0, ["hatirlat"]) }), verb == rest.count - 1, moment.days.isEmpty else { return nil }
        var left = Array(rest[..<verb])
        if left.last?.plain == "var" { left.removeLast() }
        guard let last = left.last else { return nil }
        let lastPlain = last.plain
        if let ending = last.ending, ["a", "e", "ya", "ye"].contains(ending) { return nil }
        if ["masini", "mesini"].contains(where: lastPlain.hasSuffix) || lastPlain.hasSuffix("sin") || lastPlain.hasSuffix("sun") { return nil }
        let isOwn = ["mayi", "meyi", "mami", "memi", "mak", "mek"].contains { lastPlain.hasSuffix($0) && lastPlain.count > $0.count + 1 }
        let hasDative = left.contains { word in
            if let ending = word.ending { return ["a", "e", "ya", "ye"].contains(ending) }
            return word.plain.count > 3 && ["a", "e", "ya", "ye"].contains { word.plain.hasSuffix($0) }
        }
        if hasDative && !isOwn { return nil }
        let action: Word?
        if ["mak", "mek"].contains(where: lastPlain.hasSuffix), lastPlain.count > 4, !["yemek", "ekmek"].contains(lastPlain) {
            action = Word(said: String(last.said.dropLast(3)), plain: String(lastPlain.dropLast(3)), ending: nil)
        } else {
            action = Self.asOrder(last)
        }
        left.removeLast()
        guard let action, Self.isPlain(left + [action, last]) else { return nil }
        let title = title(left + [action])
        if moment.isEmpty { return .reminder(title: title, at: nil, days: []) }
        var full = moment
        if full.clock == nil, full.exact == nil { full.clock = Self.usual[full.part ?? .morning] }
        return full.date(after: now, calendar: calendar, for: .appointment).map { .reminder(title: title, at: $0, days: []) }
    }

    var event: Order? {
        let places: Set<String> = ["takvime", "takvimime", "takvimine", "ajandaya", "ajandama"]
        let isCalendar = plain.contains(where: places.contains)
        var left = rest.filter { !places.contains($0.plain) && $0.plain != "var" }
        guard let verb = left.lastIndex(where: { isVerb($0, ["ekle", "koy", "yaz", "kaydet", "olustur"]) }), moment.days.isEmpty, moment.clock != nil else { return nil }
        left.remove(at: verb)
        let isAppointment = left.contains { word in Self.appointments.contains { word.plain.hasPrefix($0) } }
        guard let last = left.popLast(), isCalendar || isAppointment, Self.isPlain(left + [last]) else { return nil }
        let title = title(left + [Self.asOrder(last) ?? last])
        return moment.date(after: now, calendar: calendar, for: .appointment).map { .event(title: title, start: $0, end: nil, days: []) }
    }

    var agenda: Order? {
        let anchors: Set<String> = ["takvimimde", "takvimde", "takvimimdeki", "ajandamda", "ajandamdaki", "ajandam", "programimda", "programimdaki", "programim", "programimi", "programlarimi", "randevularim", "toplantilarim", "randevum", "toplantim", "etkinlikler", "etkinlikleri"]
        guard isOnly(anchors, with: ["ne", "neler", "var", "mi", "nedir", "goster", "soyle", "oku", "neymis", "diyor"]), isAboutDay else { return nil }
        return .agenda(day: moment.day ?? calendar.startOfDay(for: now))
    }

    var weather: Order? {
        let places = rest.filter { ["da", "de", "ta", "te"].contains($0.ending ?? "") }
        let about = Request(moment: moment, rest: rest.filter { !places.contains($0) }, isQuestion: isQuestion, now: now, calendar: calendar)
        guard places.count <= 1, isAboutDay,
              about.isOnly(["hava", "havalar", "yagmur", "kar", "gunes", "disarisi", "havada"], with: ["nasil", "olacak", "durumu", "nedir", "ne", "kac", "derece", "dereceydi", "yagacak", "yagar", "mi", "mu", "var", "soyle", "serin", "olur", "ustu", "peki", "kapali", "denize", "girilir", "sicak", "yagmurlu", "su", "an", "hani", "yani", "kisaca", "disari", "cikabilir", "miyim", "diyor", "bir", "bak", "ruzgarli", "soguk"]) else { return nil }
        let place = places.first?.said.split { "'’‘`".contains($0) }.first.map(String.init)
        return .weather(day: moment.day ?? calendar.startOfDay(for: now), place: place)
    }

    var fact: Order? {
        let asking: Set<String> = ["ne", "kac", "kacta", "nedir", "soyle", "goster", "kadar", "yuzde", "telefonun", "telefonumun", "telefonda", "durumu", "su", "an", "anda", "hangi", "kaldi", "var", "seviyesi", "mi", "mu", "oldu", "olmus", "numarasi", "yuklu", "yani"]
        let today = calendar.startOfDay(for: now)
        if moment.isEmpty || moment == Moment(day: today) {
            if isOnly(["gunlerden", "kaci", "tarih", "tarihi", "kacindayiz", "kaciyiz", "gundeyiz", "gunu", "gun"], with: asking.union(["ayin"])) { return .fact(.date) }
        }
        guard moment.isEmpty else { return nil }
        if isOnly(["saat"], with: asking), plain.contains("kac") || (plain.contains("kacta") && plain.count > 2) { return .fact(.time) }
        if isOnly(["pil", "pilim", "pilin", "pili", "sarj", "sarjim", "sarjin", "sarji", "batarya", "bataryam", "bataryasi"], with: asking) { return .fact(.battery) }
        if isOnly(["ses", "sesi", "sesim"], with: asking.union(["seviyesi", "seviyem", "acik"])) { return .fact(.loudness) }
        let versions: Set<String> = ["ios", "surum", "surumu", "surumum", "surumunu", "surumumu", "versiyon", "versiyonu", "versiyonum", "versiyonunu"]
        if isOnly(versions, with: asking), plain.contains(where: { $0 != "ios" && versions.contains($0) }) { return .fact(.version) }
        if isOnly(["alan", "alanim", "yer", "depolama", "depolamada", "hafiza", "hafizada", "hafizam"], with: asking.union(["bos", "gb"])),
           plain.contains("bos") || plain.contains("kaldi") || plain.contains("hafiza") || plain.contains("hafizada") || plain.contains("hafizam") || plain.contains("depolama") || plain.contains("depolamada") || plain.contains("alan") || plain.contains("alanim") { return .fact(.storage) }
        return nil
    }

    var undo: Order? {
        guard moment.isEmpty else { return nil }
        let wanted = plain.filter { !["onu", "bunu", "sunu"].contains($0) }
        return [["geri", "al"], ["iptal", "et"], ["vazgectim"], ["vazgec"]].contains(wanted) ? .undo : nil
    }

    /// Only a day was said (with or without a part of it), or nothing about time at all.
    private var isAboutDay: Bool { moment.clock == nil && moment.exact == nil && moment.days.isEmpty }

    // MARK: titles

    /// Words that mean there is more to it than a title: a condition, a correction, a time that was not understood.
    private static let telling: Set<String> = [
        "ve", "ama", "veya", "ya", "yok", "hayir", "degil", "pardon", "yani", "diye", "gibi", "kadar", "eger", "varsa", "yoksa", "gerektigini", "gerek", "hep", "de", "da",
        "sonra", "once", "her", "hafta", "haftaya", "gelecek", "onumuzdeki", "ayin", "gunleri", "saat", "saatte", "dakika", "aksama", "sabaha", "ogleye", "geceye",
        "arasi", "rica", "etsem", "zahmet", "unutma",
    ]
    private static let calendarWords = ["pazartesi", "sali", "carsamba", "persembe", "cuma", "ocak", "ocag", "subat", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik", "yarin", "bugun"]
    /// "varınca", "binince", "arayacağım": something has to happen first, or is a sentence of its own.
    private static let clauses = ["inca", "ince", "unca", "unce", "cagim", "cegim", "iyor", "uyor", "ken", "lirim"]

    /// "boşsam", "gelirsen", "biterse": a condition the model has to read. Names and common nouns keep their letters.
    private static func isCondition(_ word: Word) -> Bool {
        guard word.said.first?.isUppercase != true, !["aksam", "masa", "kasa", "pasta", "ayse"].contains(word.plain) else { return false }
        return ["sam", "sem", "san", "sen", "sa", "se"].contains { word.plain.hasSuffix($0) }
    }

    private static func isPlain(_ words: [Word]) -> Bool {
        words.indices.allSatisfy { at in
            let word = words[at].plain
            return !telling.contains(word) && Number.at(at, in: words) == nil && !word.contains(where: \.isNumber)
                && !calendarWords.contains(where: word.hasPrefix) && !clauses.contains(where: word.hasSuffix) && !isCondition(words[at])
        }
    }
    private static let appointments = ["randevu", "toplanti", "gorusme", "ders", "sinav", "mac", "ucus", "ucak", "yemeg", "yemek", "bulusma", "parti", "muayene", "kontrol", "mulakat", "konser", "sinema", "tiyatro", "antrenman", "dogum"]
    private static let durationUnits: Set<String> = ["saniye", "saniyelik", "sn", "dakika", "dakikalik", "dakka", "dk", "saat", "saatlik", "gun", "gunluk"]
    private static let usual: [Moment.Part: Moment.Clock] = [
        .morning: .init(hour: 9, minute: 0), .noon: .init(hour: 12, minute: 0), .afternoon: .init(hour: 15, minute: 0),
        .evening: .init(hour: 19, minute: 0), .night: .init(hour: 21, minute: 0),
    ]

    private func title(_ words: [Word]) -> String {
        let text = words.map(\.said).joined(separator: " ")
        let turkish = Locale(identifier: "tr_TR")
        return text.prefix(1).uppercased(with: turkish) + text.dropFirst()
    }

    /// "almayı" is what one is reminded of, "al" is what the list says. Nil if it is neither that nor a plain noun.
    private static func asOrder(_ word: Word) -> Word? {
        guard word.ending == nil else { return nil }
        for ending in ["mayi", "meyi", "mami", "memi"] where word.plain.hasSuffix(ending) && word.plain.count > ending.count + 1 {
            return Word(said: String(word.said.dropLast(ending.count)), plain: String(word.plain.dropLast(ending.count)), ending: nil)
        }
        // "randevusunu", "kitabını": an accusative after a vowel belongs to the thing itself
        if word.plain.hasSuffix("nu") || word.plain.hasSuffix("ni"), word.plain.count > 3 {
            let stem = String(word.plain.dropLast(2))
            if let last = stem.last, "aiu".contains(last) { return Word(said: String(word.said.dropLast(2)), plain: stem, ending: nil) }
        }
        let isObject = ["i", "u"].contains { word.plain.hasSuffix($0) }
        return isObject ? nil : word
    }
}
