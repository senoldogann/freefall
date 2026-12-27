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
        if let near = NearbyKinds.order(all) { return .near(near) }
        if let distance = distance(all, now: now) { return .answer(distance) }
        guard let (moment, rest) = TimeReader(now: now, calendar: calendar).read(all) else { return nil }
        let request = Request(moment: moment, rest: rest.filter { !["bir", "bi"].contains($0.plain) }, isQuestion: isQuestion, now: now, calendar: calendar)
        return request.alarms ?? request.alarm ?? request.reminder ?? request.event ?? request.agenda ?? request.weather ?? request.fact ?? request.undo
    }

    /// "Yedideki alarmı sil", "yarınki 7 alarmını iptal et": the one at seven is the one that rings at seven.
    private func silence(_ all: [Word], isQuestion: Bool, now: Date) -> Order? {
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
        return Request(moment: moment, rest: rest.filter { !["bir", "bi"].contains($0.plain) }, isQuestion: isQuestion, now: now, calendar: calendar).silence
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
        let nouns: Set<String> = ["zamanlayici", "zamanlayiciyi", "sayac", "sayaci", "timer", "geri", "sayim"]
        let wants = rest.filter { !nouns.contains($0) && !["bir", "bi"].contains($0) }
        guard seconds > 0, wants.count <= 1 else { return nil }
        let isNamed = rest.contains(where: nouns.contains)
        let isWanted = wants.isEmpty ? isNamed : Verb.is(wants[0], among: isNamed ? ["kur", "baslat", "ayarla", "ac", "koy"] : ["say"], isQuestion: isQuestion)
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
        if let wake {
            left.remove(at: wake)
            guard let me = left.firstIndex(where: { $0.plain == "beni" }) else { return nil }
            left.remove(at: me)
        } else {
            guard let noun = left.firstIndex(where: { ["alarm", "alarmi", "alarmimi"].contains($0.plain) }) else { return nil }
            left.remove(at: noun)
            guard let verb = left.firstIndex(where: { isVerb($0, ["kur", "ayarla", "koy", "ekle", "calsin", "olsun"]) }) else { return nil }
            left.remove(at: verb)
        }
        // "okul için alarm kur" names it; other words mean something else
        if left.last?.plain == "icin" { left.removeLast() } else if !left.isEmpty { return nil }
        guard left.count <= 3, Self.isPlain(left), let date = moment.date(after: now, calendar: calendar, for: wake == nil ? .alarm : .waking) else { return nil }
        return .alarm(Order.Alarm(at: date, days: moment.days, label: title(left)))
    }

    /// "14:00 alarmını sil", "bütün alarmları kapat", "sayacı iptal et"
    var silence: Order? {
        var left = rest
        left.removeAll { TimeReader.isPart($0.plain) }
        guard let verb = left.lastIndex(where: { isVerb($0, ["sil", "kaldir", "kapat", "durdur", "sustur", "et", "ed"]) }) else { return nil }
        // "iptal et", "iptal eder misin"
        let isHalf = isVerb(left.remove(at: verb), ["et", "ed"])
        if isHalf {
            guard let cancel = left.lastIndex(where: { $0.plain == "iptal" }) else { return nil }
            left.remove(at: cancel)
        }
        let isEvery = left.contains { ["butun", "tum", "hepsini", "tumunu"].contains($0.plain) }
        left.removeAll { ["butun", "tum", "hepsini", "tumunu", "kurulu", "kurdugun"].contains($0.plain) }
        let timers: Set<String> = ["sayac", "sayaci", "sayacimi", "sayaclari", "sayaclarimi", "zamanlayici", "zamanlayiciyi", "zamanlayicimi", "zamanlayicilari", "timer"]
        if left.count == 1, timers.contains(left[0].plain), moment.isEmpty { return .silence(.timers) }
        guard let noun = left.firstIndex(where: { ["alarm", "alarmi", "alarmini", "alarmimi", "alarmlari", "alarmlarimi", "alarmlarini"].contains($0.plain) }) else { return nil }
        let said = isEvery ? "" : left.remove(at: noun).plain
        let isMany = isEvery || said.hasPrefix("alarmlar")
        if isMany { return left.allSatisfy({ $0.plain.hasPrefix("alarm") }) && moment.isEmpty ? .silence(.everyAlarm) : nil }
        // "7 alarmını": a bare number is no time anywhere else
        var moment = moment
        if moment.clock == nil, let number = Number.at(0, in: left), number.length == left.count, number.ending == nil, number.value < 24 {
            moment.clock = .init(hour: number.value, minute: 0)
            left = []
        }
        // "okul alarmını": whether there is one the hands know
        if moment.isEmpty, said == "alarmini", noun == left.count, (1...3).contains(left.count), Self.isPlain(left) { return .silence(.named(left.map(\.said).joined(separator: " "))) }
        guard left.isEmpty, moment.exact == nil, moment.days.isEmpty else { return nil }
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
        // "Ali'ye hatırlat" is not for the owner, "hatırlat diye yaz" is not for us
        guard let verb = rest.firstIndex(where: { isVerb($0, ["hatirlat"]) }), verb == 0 || verb == rest.count - 1, moment.days.isEmpty,
              !rest.contains(where: { ["a", "e", "ya", "ye"].contains($0.ending ?? "") }) else { return nil }
        var left = rest
        left.remove(at: verb)
        if left.last?.plain == "var" { left.removeLast() }
        guard let last = left.popLast(), let thing = Self.asOrder(last), Self.isPlain(left + [thing]) else { return nil }
        let title = title(left + [thing])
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
        let anchors: Set<String> = ["takvimimde", "takvimde", "ajandamda", "programimda", "programim", "randevularim", "toplantilarim", "randevum", "toplantim"]
        guard isOnly(anchors, with: ["ne", "neler", "var", "mi", "nedir", "goster", "soyle", "oku", "neymis"]), isAboutDay else { return nil }
        return .agenda(day: moment.day ?? calendar.startOfDay(for: now))
    }

    var weather: Order? {
        let places = rest.filter { ["da", "de", "ta", "te"].contains($0.ending ?? "") }
        let about = Request(moment: moment, rest: rest.filter { !places.contains($0) }, isQuestion: isQuestion, now: now, calendar: calendar)
        guard places.count <= 1, isAboutDay,
              about.isOnly(["hava", "havalar", "yagmur"], with: ["nasil", "olacak", "durumu", "nedir", "ne", "kac", "derece", "yagacak", "mi", "var", "soyle"]) else { return nil }
        let place = places.first?.said.split { "'’‘`".contains($0) }.first.map(String.init)
        return .weather(day: moment.day ?? calendar.startOfDay(for: now), place: place)
    }

    var fact: Order? {
        let asking: Set<String> = ["ne", "kac", "nedir", "soyle", "goster", "kadar", "yuzde", "telefonun", "telefonumun", "telefonda", "durumu", "su", "an", "anda", "hangi", "kaldi", "var", "seviyesi", "kacta"]
        let today = calendar.startOfDay(for: now)
        if moment.isEmpty || moment == Moment(day: today) {
            if isOnly(["gunlerden", "kaci", "tarih"], with: asking.union(["ayin"])) { return .fact(.date) }
        }
        guard moment.isEmpty else { return nil }
        if plain.contains("kac"), isOnly(["saat"], with: asking) { return .fact(.time) }
        if isOnly(["pil", "pilim", "pilin", "pili", "sarj", "sarjim", "sarjin", "sarji", "batarya", "bataryam", "bataryasi"], with: asking) { return .fact(.battery) }
        if isOnly(["ses", "sesi", "sesim"], with: asking.union(["seviyesi", "acik"])) { return .fact(.loudness) }
        if isOnly(["ios", "surum", "surumu", "surumum", "surumunu", "surumumu", "versiyon", "versiyonu", "versiyonum", "versiyonunu"], with: asking) { return .fact(.version) }
        if isOnly(["alan", "yer", "depolama", "depolamada", "hafiza", "hafizada", "hafizam"], with: asking.union(["bos", "gb"])), plain.contains("bos") || plain.contains("kaldi") { return .fact(.storage) }
        return nil
    }

    var undo: Order? {
        guard moment.isEmpty else { return nil }
        let wanted = plain.filter { !["onu", "bunu", "sunu"].contains($0) }
        return [["geri", "al"], ["iptal", "et"], ["vazgectim"], ["vazgec"]].contains(wanted) ? .undo : nil
    }

    /// Only a day was said, or nothing about time at all.
    private var isAboutDay: Bool { moment.clock == nil && moment.exact == nil && moment.days.isEmpty && (moment.part == nil || moment.day == nil) }

    // MARK: titles

    /// Words that mean there is more to it than a title: a condition, a correction, a time that was not understood.
    private static let telling: Set<String> = [
        "ve", "ama", "veya", "ya", "yok", "hayir", "degil", "pardon", "yani", "diye", "gibi", "kadar", "eger", "varsa", "yoksa", "gerektigini", "gerek", "hep", "de", "da",
        "sonra", "once", "her", "hafta", "haftaya", "gelecek", "onumuzdeki", "ayin", "gunu", "gunleri", "saat", "saatte", "dakika", "aksama", "sabaha", "ogleye", "geceye",
        "arasi", "rica", "etsem", "zahmet", "unutma",
    ]
    private static let calendarWords = ["pazartesi", "sali", "carsamba", "persembe", "cuma", "ocak", "ocag", "subat", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik", "yarin", "bugun"]
    /// "varınca", "binince", "arayacağım": something has to happen first, or is a sentence of its own.
    private static let clauses = ["inca", "ince", "unca", "unce", "cagim", "cegim", "iyor", "uyor", "ken", "lirim"]

    private static func isPlain(_ words: [Word]) -> Bool {
        words.indices.allSatisfy { at in
            let word = words[at].plain
            return !telling.contains(word) && Number.at(at, in: words) == nil && !word.contains(where: \.isNumber)
                && !calendarWords.contains(where: word.hasPrefix) && !clauses.contains(where: word.hasSuffix)
        }
    }
    private static let appointments = ["randevu", "toplanti", "gorusme", "ders", "sinav", "mac", "ucus", "ucak", "yemeg", "yemek", "bulusma", "parti", "muayene", "kontrol", "mulakat", "konser", "sinema", "tiyatro", "antrenman", "dogum"]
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
        let isObject = ["i", "u"].contains { word.plain.hasSuffix($0) }
        return isObject ? nil : word
    }
}
