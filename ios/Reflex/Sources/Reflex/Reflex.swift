import Foundation

/// Understands plain requests at once, without a model. It has to account for every word: a sentence that says anything
/// it does not know is left to somebody who understands more.
public struct Reflex: Sendable {
    private let calendar: Calendar

    public init(calendar: Calendar) { self.calendar = calendar }

    public func order(for sentence: String, now: Date) -> Order? {
        let said = words(in: sentence)
        let isQuestion = said.contains { ["misin", "misiniz", "musun", "musunuz"].contains($0.plain) }
        let all = said.filter { !Self.courtesies.contains($0.plain) }
        guard !all.isEmpty else { return nil }
        if let timer = timer(all, isQuestion: isQuestion, now: now) { return timer }
        guard let (moment, rest) = TimeReader(now: now, calendar: calendar).read(all) else { return nil }
        let request = Request(moment: moment, rest: rest.filter { !["bir", "bi"].contains($0.plain) }, isQuestion: isQuestion, now: now, calendar: calendar)
        return request.alarm ?? request.reminder ?? request.event ?? request.agenda ?? request.weather ?? request.fact ?? request.undo
    }

    /// Say nothing about what is wanted.
    private static let courtesies: Set<String> = [
        "lutfen", "bana", "hadi", "hemen", "simdi", "acaba", "freefall", "hey", "misin", "misiniz", "musun", "musunuz", "benim", "tam",
        "e", "ee", "eee", "i", "ii", "iii", "hmm", "sey", "ya", "kanka", "abi", "abla", "hocam", "canim", "tatlim",
    ]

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
        let asking: Set<String> = ["ne", "kac", "nedir", "soyle", "goster", "kadar", "yuzde", "telefonun", "telefonumun", "telefonda", "durumu", "su", "an", "hangi", "kaldi", "var", "seviyesi", "kacta"]
        let today = calendar.startOfDay(for: now)
        if moment.isEmpty || moment == Moment(day: today) {
            if isOnly(["gunlerden", "kaci", "tarih"], with: asking.union(["ayin"])) { return .fact(.date) }
        }
        guard moment.isEmpty else { return nil }
        if plain.contains("kac"), isOnly(["saat"], with: asking) { return .fact(.time) }
        if isOnly(["pil", "pilim", "pilin", "sarj", "sarjim", "sarjin", "batarya", "bataryam"], with: asking) { return .fact(.battery) }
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
        "sonra", "once", "her", "hafta", "haftaya", "gelecek", "onumuzdeki", "ayin", "gunu", "gunleri", "saat", "saatte", "dakika", "aksama", "sabaha", "ogleye", "ogle", "geceye",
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
