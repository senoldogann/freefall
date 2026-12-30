import Foundation

/// Understands plain English requests at once, without a model, as `Reflex` does in Turkish. It has to account for every word: each
/// request is a pattern that the whole sentence fits, and what is free in it, a title, a name or a place, may not hold a word that
/// would change what is meant.
public struct EnglishReflex: Sendable {
    private let calendar: Calendar

    public init(calendar: Calendar) { self.calendar = calendar }

    public func order(for sentence: String, now: Date) -> Order? {
        let words = EnglishWord.withoutCourtesies(EnglishWord.list(sentence))
        guard !words.isEmpty else { return nil }
        // what has a title keeps every word, all else loses what only trails after it
        return command(EnglishWord.withoutTails(words), now: now) ?? titled(words, now: now)
    }

    private func command(_ words: [EnglishWord], now: Date) -> Order? {
        let text = words.map(\.plain).joined(separator: " ")
        if let fact = Self.fact(text) { return .fact(fact) }
        if let seconds = Self.timer(words.map(\.plain)) { return .timer(seconds: seconds) }
        if Self.undo.match(text) != nil { return .undo }
        if let place = Self.forgottenPlaces.first(where: { $0.1.match(text) != nil })?.0 { return .forgetPlace(place) }
        if let loudness = Loudness(english: text) { return .loudness(loudness) }
        if let chance = Chance(english: words.map(\.plain)) { return .chance(chance) }
        if let answer = EnglishSum.answer(to: words.map(\.plain)) { return .answer(answer) }
        if let answer = EnglishMeasure.answer(to: words.map(\.plain)) { return .answer(answer) }
        if let exchange = Exchange(english: words.map(\.plain)) { return .exchange(exchange) }
        if let kind = EnglishPlaces.kind(text) { return .near(kind) }
        guard let said = EnglishTime(now: now, calendar: calendar).read(words) else { return nil }
        return silence(said, now: now) ?? alarms(said) ?? alarm(said, now: now) ?? agenda(said, now: now) ?? weather(said, now: now)
    }

    private func titled(_ all: [EnglishWord], now: Date) -> Order? {
        let time = EnglishTime(now: now, calendar: calendar)
        var words = all
        // "for sunday at noon dear": after a time or the calendar a name cannot belong to a title
        while let rest = EnglishWord.withoutLastAddress(words), ["calendar", "diary"].contains(rest.last?.plain) || time.read(rest)?.words.last?.plain == EnglishSentence.time {
            words = rest
        }
        guard let said = time.read(words) else { return nil }
        return reminder(said, now: now) ?? event(said, now: now)
    }

    // MARK: the phone itself

    private static let facts: [(Fact, EnglishPattern)] = ([
        (.time, "(?:(?:tell me|check|do you have|got|do you know) )?(?:the )?time|what time is it|(?:tell me )?what hour (?:is it|it is)|whats the time|what is the time|(?:tell me |do you know |check )?what time it is|what time have (?:we|i) got"),
        (.date, "(?:(?:whats|what is|tell me) )?(?:todays date|the date|date)(?: today)?|what (?:day|date) is (?:it|today)(?: today)?|which day is (?:it|today)(?: today)?|what is the day today"),
        (.battery, "(?:(?:whats|what is|hows|how is|check|show me|tell me|give me) )?\(EnglishPattern.own)battery(?: (?:level|percentage|status|life))?(?: (?:at|on|like|looking))?"
            + "|(?:whats|what is|check|show me) \(EnglishPattern.own)charge(?: level)?(?: at)?"
            + "|how much (?:battery|charge|power)(?: life)?(?: (?:do i have|have i got|have i|i have|i got|is there|is))?(?: still)?(?: (?:left|remaining|available))?(?: on \(EnglishPattern.own)phone)?"
            + "|(?:what|how many) percent(?:age)? (?:am i on|is \(EnglishPattern.own)(?:phone|battery)(?: (?:at|on))?)"),
        (.version, "(?:what|which) (?:ios|ios version|version of ios) (?:am i (?:on|running|using)|is (?:this|it|this phone|my phone|this iphone)(?: (?:on|running|using))?|do i have|have i got|i have)"
            + "|(?:whats|what is) \(EnglishPattern.own)ios version|\(EnglishPattern.own)ios version"),
        (.storage, "(?:tell me )?how much (?:(?:free )?storage|free space)(?: (?:do i have|have i got|have i|i have|i got|is there|is))?(?: still)?(?: (?:left|free|available))?(?: on \(EnglishPattern.own)phone)?"
            + "|how much (?:space|room) (?:do i have|have i got|have i|i have|is there|is)(?: still)? (?:left|free|available)(?: on \(EnglishPattern.own)phone)?|how much (?:free )?space do i have"
            + "|what (?:free )?storage do i have(?: (?:left|free))?|(?:(?:whats|what is) )?\(EnglishPattern.own)free (?:storage|space)|storage left"),
        (.loudness, "how loud is (?:this |\(EnglishPattern.own))(?:volume|phone|sound)(?: set(?: at| to)?)?|how (?:high|low) is \(EnglishPattern.own)(?:volume|sound)(?: set(?: at| to)?)?"
            + "|(?:whats|what is) \(EnglishPattern.own)volume(?: (?:set to|set at|on|at|level))?|what volume is (?:this |\(EnglishPattern.own))phone(?: (?:on|at|set to))?|\(EnglishPattern.own)volume level"),
    ] as [(Fact, String)]).map { ($0.0, EnglishPattern($0.1)) }

    private static func fact(_ text: String) -> Fact? { facts.first { $0.1.match(text) != nil }?.0 }

    private static let undo = EnglishPattern(
        "undo(?: that| it| this)?(?: last (?:bit|one|thing|action))?|undo (?:the )?last(?: bit| one| thing| action)?|take that back|take back (?:the )?last(?: bit| one| thing)?"
            + "|take back what (?:i|you) just did|reverse that"
    )

    /// "forget where i live", "delete my saved work location"
    private static let forgottenPlaces = [("home", "(?:home|house)", "i live|my home is|home is"), ("work", "(?:work|office)", "i work|my work is|work is|my office is")].map { place, nouns, wheres in
        (place, EnglishPattern(
            "(?:forget|delete|remove|erase|clear) (?:where (?:\(wheres))|(?:(?:my|the) )?(?:saved )?\(nouns) (?:location|address)|(?:the )?(?:saved )?(?:location|address) of my \(nouns))"
        ))
    }

    private static let timers = [
        "(?:(?:set|start|create|make|begin|run|put|put on|pop|pop on|stick|stick on|whack|whack on|chuck|chuck on|give me|get me|i need|i want|id like|i would like|can i get|can i have|gimme|set me|make me|do me|can you do me|start me) )?"
            + "(?:(?:a|an|and|the|my|another|a new|new|me a) )?(?:# )?(?:timer|countdown)(?: on)?(?: (?:for|of))?(?: #)?(?: on)?",
        "(?:give me|set|put|stick) # on (?:(?:a|the|my) )?timer",
        "start (?:(?:a|the|my) )?timer (?:for |of )?#",
        "(?:count ?down|countdown from)(?: from| for)? #",
    ].map(EnglishPattern.init)

    /// "set a timer for ten minutes", "five minute timer", "count down 90 seconds"
    private static func timer(_ words: [String]) -> Int? {
        var rest: [String] = [], lengths: [Int] = []
        var at = 0
        while at < words.count {
            if let found = EnglishTime.duration(at, words) {
                rest.append("#")
                lengths.append(found.seconds)
                at += found.length
            } else {
                rest.append(words[at])
                at += 1
            }
        }
        let text = withoutPurpose(rest.joined(separator: " "), after: "#|timer|countdown")
        return lengths.count == 1 && timers.contains { $0.match(text) != nil } ? lengths[0] : nil
    }

    /// What it is for, "for the roast", is left out at the very end. Only with "called" is it a name.
    private static func withoutPurpose(_ text: String, after: String) -> String {
        guard let found = EnglishPattern("(?<kept>.*(?:\(after))) for (?:the|my) (?<purpose>[a-z]+(?: [a-z]+)?)").match(text), let kept = found["kept"], let purpose = found["purpose"] else { return text }
        // a time, a second request or another device is more than a purpose
        let more: Set<String> = ["and", "or", "next", "last", "rest", "whole", "phone", "iphone", "ipad", "watch", "tv", "speaker", "computer", "when", "if"]
        return purpose.split(separator: " ").map(String.init).allSatisfy { !more.contains($0) && !isTimeWord($0) } ? kept : text
    }

    // MARK: alarms

    private static let verbs = "(?:cancel|delete|remove|clear|stop|turn off|switch off|shut off|knock off|get rid of|silence|disable|close|kill|scrap|bin)"
    /// Before what is meant, or nothing at all.
    private static let which = "(?:(?:the|my|this|that|those|these) )?"
    /// A single timer is not all timers, as in Turkish: only the plural means every one.
    private static let silenceTimers = [
        "\(verbs) (?:(?:all|all of|every) )?\(which)timers",
        "(?:turn|switch) (?:(?:all|all of) )?\(which)timers off",
    ].map(EnglishPattern.init)
    private static let silenceAll = [
        "\(verbs) (?:(?:all|all of|every) \(which)alarms?|\(which)alarms)(?: (?:the lot|all) of them| the lot)?",
        "(?:turn|switch) (?:(?:all|all of) )?\(which)alarms off",
        "(?:turn|switch) (?:the lot|all) of them off (?:all )?\(which)alarms",
        "all \(which)alarms off",
    ].map(EnglishPattern.init)
    private static let silenceOne = [
        "\(verbs) \(which)(?:one and only )?(?:@ )?alarm(?:(?: of)? @)?",
        "(?:turn|switch) \(which)(?:@ )?alarm off",
    ].map(EnglishPattern.init)
    private static let silenceNamed = [
        "\(verbs) \(which)(?<name>[^@]+) alarm",
        "\(verbs) \(which)alarm (?:called|named|labelled|labeled) (?<name>[^@]+)",
        "(?:turn|switch) \(which)(?<name>[^@]+) alarm off",
    ].map(EnglishPattern.init)

    /// Words that never are the name of an alarm: they say which one, or what kind of thing is meant.
    private static let noNames: Set<String> = [
        "a", "an", "the", "my", "next", "first", "last", "latest", "other", "second", "third", "new", "old", "another", "all", "every", "only", "one", "that", "this", "current", "same",
        "fire", "burglar", "smoke", "car", "security", "house", "loud", "quiet", "silent", "gentle", "quick", "backup", "recurring", "repeating", "daily", "weekly", "weekday", "weekend",
        "morning", "afternoon", "evening", "night", "early", "late", "for", "to", "at", "on", "and", "or", "not", "no", "dont", "toms",
    ]

    private static func isName(_ name: String) -> Bool {
        let words = name.split(separator: " ").map(String.init)
        return (1...3).contains(words.count) && words.allSatisfy { !noNames.contains($0) && !isTimeWord($0) && !$0.contains(where: \.isNumber) && EnglishNumber.small(0, [$0]) == nil }
    }

    /// What was said to be a name may be a word that would not be taken for one: "Early shift", "night shift".
    private static func isSaidName(_ name: String) -> Bool {
        let words = name.split(separator: " ").map(String.init)
        let parts: Set<String> = ["morning", "afternoon", "evening", "night"]
        let more: Set<String> = ["a", "an", "the", "and", "or", "for", "to", "at", "on", "not", "no", "dont", "next", "every"]
        return (1...3).contains(words.count) && words.allSatisfy { !more.contains($0) && (parts.contains($0) || !isTimeWord($0)) && !$0.contains(where: \.isNumber) && EnglishNumber.small(0, [$0]) == nil }
    }

    private func silence(_ said: EnglishSentence, now: Date) -> Order? {
        let text = said.text, moment = said.moment
        if moment.isEmpty, Self.silenceTimers.contains(where: { $0.match(text) != nil }) { return .silence(.timers) }
        if moment.isEmpty, Self.silenceAll.contains(where: { $0.match(text) != nil }) { return .silence(.everyAlarm) }
        // "cancel the alarm" fits these, too, with "the" for a name, which is none
        if moment.isEmpty, let found = Self.silenceNamed.lazy.compactMap({ $0.match(text) }).first(where: { $0["name"].map(Self.isName) == true }), let places = found.places("name") {
            return .silence(.named(said.said(places)))
        }
        guard Self.silenceOne.contains(where: { $0.match(text) != nil }) else { return nil }
        if moment.isEmpty { return .silence(.alarm(nil)) }
        guard moment.exact == nil, moment.days.isEmpty, let clock = moment.clock, let date = moment.date(after: now, calendar: calendar, for: .alarm) else { return nil }
        let isOpen = moment.part == nil && !clock.isCertain && clock.hour <= 12
        let hour = isOpen ? clock.hour : calendar.component(.hour, from: date)
        return .silence(.alarm(.init(hour: hour, minute: clock.minute, isOpen: isOpen, day: moment.day)))
    }

    private static let listing = EnglishPattern(
        "(?:what|which) alarms (?:do i have(?: set| on)?|i have|are (?:set|on)|have i got(?: set| on| on the go)?)|(?:tell me )?what alarms are (?:on|set)|what are \(EnglishPattern.own)alarms"
            + "|(?:show|list|read)(?: me)?(?: out)? (?:(?:all|all of) )?\(EnglishPattern.own)alarms|do i have any alarms(?: set| on)?|(?:when|what time) is \(EnglishPattern.own)alarm(?: set for)?"
    )

    private func alarms(_ said: EnglishSentence) -> Order? {
        said.moment.isEmpty && Self.listing.match(said.text) != nil ? .alarms : nil
    }

    private static let setting = [
        "(?:@ )*(?:(?:set|create|make|add|put|pop|stick|whack|chuck|get me|i need|i want|give me|gimme|set me|make me|do me|do|id like|i would like|can i get|can i have) )?(?:(?:an|a|and|the|another|my|one) )?(?:(?:new|repeating|recurring) )*(?:@ )?"
            + "alarm(?: on)?(?: @)*(?: (?:called|named|name|with name|with the name|labelled|labeled) (?<name>[^@]+?))?(?: @)*",
        "(?:@ )*(?:set|create|make|add|put|pop|stick) (?:an|a) (?<name>[^@]+?) alarm(?: on)?(?: @)+",
    ].map(EnglishPattern.init)
    private static let waking = EnglishPattern("(?:@ )*(?:wake me(?: up)?|get me up)(?: @)+")

    private func alarm(_ said: EnglishSentence, now: Date) -> Order? {
        let text = Self.withoutPurpose(said.text, after: EnglishSentence.time)
        let isWaking = Self.waking.match(text) != nil
        var label = ""
        if !isWaking {
            guard let found = Self.setting.lazy.compactMap({ $0.match(text) }).first else { return nil }
            if let name = found["name"], let places = found.places("name"), !["wake up", "wakeup"].contains(name) {
                let isSaid = ["called", "named", "name"].contains(where: { text.contains(" \($0) \(name)") })
                guard isSaid ? Self.isSaidName(name) : Self.isName(name) else { return nil }
                label = said.said(places).withCapital
            }
        }
        // one that is to come back has to say when
        guard !said.words.contains(where: { ["repeating", "recurring"].contains($0.plain) }) || !said.moment.days.isEmpty else { return nil }
        guard let date = said.moment.date(after: now, calendar: calendar, for: isWaking ? .waking : .alarm) else { return nil }
        return .alarm(Order.Alarm(at: date, days: said.moment.days, label: label))
    }

    // MARK: reminders and the calendar

    private static let weekdayNames = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
    private static let timeWords: Set<String> = Set(
        ["today", "tonight", "tomorrow", "yesterday", "morning", "afternoon", "evening", "night", "noon", "midday", "midnight", "oclock", "weekend", "weekends", "weekdays", "week", "month", "year",
         "day", "hour", "minute", "second", "min", "daily", "weekly", "monthly", "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december"]
            + weekdayNames + weekdayNames.map { $0 + "s" }
    )

    private static func isTimeWord(_ word: String) -> Bool { timeWords.contains(word) || timeWords.contains(String(word.dropLast())) }

    /// Words that mean there is more to it than a title: a condition, a correction, a second request, a time that was not understood.
    private static let telling: Set<String> = [
        "and", "or", "but", "if", "when", "whenever", "unless", "before", "after", "until", "till", "while", "once", "soon", "as", "not", "dont", "never", "no", "then", "also", "instead",
        "actually", "wait", "sorry", "rather", "scratch", "every", "each", "next", "last", "later", "times", "except", "either", "nor", "way", "am", "pm", "@",
        "bit", "few", "couple", "moment", "shortly", "sometime", "maybe", "fortnight", "lunchtime", "bedtime", "dinnertime", "teatime", "christmas", "easter", "eve", "payday", "sunrise", "sunset", "dawn", "dusk", "again", "arvo", "now",
    ]
    /// Two words that say when, although each alone could be part of a title.
    private static let tellingPairs = ["at lunch", "at dinner", "at breakfast", "at tea", "in may", "in march", "first thing"]
    /// A title cannot end in these: the rest of it is missing, or belongs to the time.
    private static let open: Set<String> = ["a", "an", "the", "to", "at", "for", "about", "around", "by", "from", "of", "than", "roughly", "approximately", "is", "are", "starts", "ends"]
    /// Point at something that only he knows.
    private static let pointing: Set<String> = ["it", "that", "this", "them", "him", "her", "there", "these", "those", "one"]

    /// Nil if the words are more than the name of one thing.
    private static func title(_ said: EnglishSentence, _ places: Range<Int>) -> String? {
        let words = said.words[places].map(\.plain)
        guard let last = words.last, !pointing.contains(last), !open.contains(last), !["for", "to", "of", "about", "with"].contains(words[0]) else { return nil }
        let text = " \(words.joined(separator: " ")) "
        guard !tellingPairs.contains(where: { text.contains(" \($0) ") }) else { return nil }
        // "pay the rent on the first": a day that was not read
        guard !words.indices.dropFirst(2).contains(where: { words[$0 - 2] == "on" && words[$0 - 1] == "the" && EnglishTime.isOrdinal(words[$0]) }) else { return nil }
        guard words.allSatisfy({ !telling.contains($0) && !isTimeWord($0) && !$0.contains(where: \.isNumber) && EnglishNumber.small(0, [$0]) == nil }) else { return nil }
        return said.said(places).withCapital
    }

    private static let reminding = [
        "(?:@ )*(?:remind me|(?:(?:set|create|add|make|give me|i need|can i get) )?(?:(?:a|my|the) )?reminder)(?: @)* to (?<title>[^@]+?)(?: @)*",
        // without "to" only before something to be done: "remind me the name of that song" is a question
        "(?:@ )*(?:remind me(?: @)*|(?:(?:set|add) )?(?:a )?reminder(?: @)+) (?<title>(?:buy|call|ring|phone|text|email|message|pay|take|get|pick|drop|send|check|water|feed|book|order|collect|return|clean|wash|charge|bring|make|write|finish|submit|renew|cancel|ask|tell|go|leave|put|move|lock|walk|post|sign) [^@]+?)(?: @)*",
    ].map(EnglishPattern.init)

    private func reminder(_ said: EnglishSentence, now: Date) -> Order? {
        guard let found = Self.reminding.lazy.compactMap({ $0.match(said.text) }).first, let places = found.places("title"), let title = Self.title(said, places), said.moment.days.isEmpty else { return nil }
        // "book a table for friday": of the table, or of the reminder
        guard !said.forTimes.contains(where: { $0 >= places.upperBound }) else { return nil }
        if said.moment.isEmpty { return .reminder(title: title, at: nil, days: []) }
        var full = said.moment
        if full.clock == nil, full.exact == nil { full.clock = Self.usual[full.part ?? .morning] }
        return full.date(after: now, calendar: calendar, for: .appointment).map { .reminder(title: title, at: $0, days: []) }
    }

    private static let usual: [Moment.Part: Moment.Clock] = [
        .morning: .init(hour: 9, minute: 0), .noon: .init(hour: 12, minute: 0), .afternoon: .init(hour: 15, minute: 0),
        .evening: .init(hour: 19, minute: 0), .night: .init(hour: 21, minute: 0),
    ]

    /// Into the calendar, where anything may be written.
    private static let entering = [
        "(?:@ )*(?:add|put|pop|stick|book|schedule|create|enter|save) (?:@ )*(?<title>[^@]+?)(?: @)* (?:to|in|into|on) \(EnglishPattern.own)(?:calendar|diary)(?: @)*",
        "(?:@ )*(?:create|add|make|set up) (?:a|an) (?:new )?(?:calendar )?event (?:called|named) (?<title>[^@]+?)(?: @)+",
        "(?:@ )*(?:(?:new|add a|create a|make a) )?calendar (?:entry|event) (?:@ )*(?:(?:called|named) )?(?<title>[^@]+?)(?: @)*",
        "(?:block out|block off) (?:@ )+for (?<title>[^@]+?)(?: @)*",
        "(?:@ )*(?:add|put|write) (?:to|in|into|on) \(EnglishPattern.own)(?:calendar|diary) (?<title>[^@]+?)(?: @)+",
        "(?:@ )*(?:create|make) (?:(?:a|an) )?(?:new )?event (?<title>[^@]+?)(?: @)+",
    ].map(EnglishPattern.init)
    /// Without the word calendar, only what is surely an appointment, or with somebody.
    private static let arranging = EnglishPattern("(?:@ )*(?:add|schedule) (?<title>[^@]+?)(?: @)+")
    private static let appointments: Set<String> = ["appointment", "meeting", "lunch", "dinner", "breakfast", "brunch", "interview", "class", "lesson", "exam", "checkup", "haircut"]
    /// Something that is sent later, and no appointment.
    private static let sendings: Set<String> = ["message", "text", "email", "call", "post", "tweet", "payment", "mail"]
    private static let elsewhere: Set<String> = ["to", "from", "list", "lists", "note", "notes", "reminder", "reminders", "calendar", "diary", "alarm", "timer", "my", "toms"]

    private func event(_ said: EnglishSentence, now: Date) -> Order? {
        let text = said.text
        let entered = Self.entering.lazy.compactMap { $0.match(text) }.first
        guard var places = (entered ?? Self.arranging.match(text))?.places("title") else { return nil }
        if places.count > 1, ["a", "an", "the"].contains(said.words[places.lowerBound].plain) { places = places.dropFirst() }
        let words = said.words[places].map(\.plain)
        let isMet = said.words.contains(where: { $0.plain == "schedule" }) && words.contains("with") && !words.contains(where: Self.sendings.contains)
        guard entered != nil || words.contains(where: Self.appointments.contains) || isMet else { return nil }
        // another list, another calendar, or a change to what is there
        guard !words.contains(where: Self.elsewhere.contains) else { return nil }
        guard let title = Self.title(said, places), said.moment.days.isEmpty else { return nil }
        var full = said.moment
        // "saturday afternoon" has its usual hour, as for a reminder
        if full.clock == nil, full.exact == nil, full.day != nil, let part = full.part { full.clock = Self.usual[part] }
        guard full.clock != nil else { return nil }
        return full.date(after: now, calendar: calendar, for: .appointment).map { .event(title: title, start: $0, end: nil, days: []) }
    }

    private static let things = "(?:meetings|appointments|events|plans)"
    private static let calendars = "(?:calendar|diary|schedule|agenda)"
    private static let agendas = [
        // without a day it is today
        "(?:whats|what is) (?:on |in )?\(EnglishPattern.own)\(calendars)(?: like)?(?: (?:for|on))?(?: @)?",
        "(?:show|read|check|tell)(?: me)? \(EnglishPattern.own)\(calendars)(?: (?:for|on))?(?: @)?",
        "what does \(EnglishPattern.own)\(calendars) look like(?: (?:for|on))?(?: @)?",
        // without a day he may mean all that are to come
        "(?:show|read|check|tell)(?: me)? \(EnglishPattern.own)(?:appointments|meetings)(?: (?:for|on))? @",
        "(?:do i have|have i got) (?:anything|something|any \(things))(?: (?:in|on) \(EnglishPattern.own)\(calendars))?(?: on)? @",
        "(?:anything|(?:got )?any \(things))(?: (?:in|on) \(EnglishPattern.own)\(calendars))?(?: for)? @",
        "(?:what do (?:i|we) have|what have (?:i|we) got|what (?:i|we) have|what am i doing)(?: (?:on|in)(?: \(EnglishPattern.own)\(calendars))?)? @",
        "whats happening (?:in|on) \(EnglishPattern.own)\(calendars)(?: @)?",
        "am i (?:free|busy) @",
        "read me @ (?:appointments|meetings|\(calendars))",
    ].map(EnglishPattern.init)

    private func agenda(_ said: EnglishSentence, now: Date) -> Order? {
        let moment = said.moment
        guard moment.clock == nil, moment.exact == nil, moment.days.isEmpty, Self.agendas.contains(where: { $0.match(said.text) != nil }) else { return nil }
        return .agenda(day: moment.day ?? calendar.startOfDay(for: now))
    }

    // MARK: weather

    private static let skies = "(?:rain|snow|freeze|be (?:sunny|hot|cold|warm|windy|cloudy|rainy|frosty|icy))"
    private static let falls = "(?:rain|snow|frost|fog|sun|sunshine|showers)"
    private static let worn = "(?:umbrella|brolly|coat|jacket|raincoat|rain jacket|sunscreen|sun cream|wellies|gloves)"
    private static let weathers: [EnglishPattern] = [
        "(?:whats|what is|hows|how is) (?:\(EnglishPattern.own)weather(?: forecast)?|(?:my|the) forecast)(?: looking)?(?: like)?(?: going to be(?: like)?)?(?: here)?",
        "(?:tell me|check|show me|get) \(EnglishPattern.own)(?:weather|forecast|weather forecast)",
        "\(EnglishPattern.own)(?:weather forecast|weather|forecast)",
        "what will the weather be(?: like)?",
        "(?:will it|is it going to|is it gonna|is it (?:supposed|meant) to) \(skies)",
        "is it (?:raining|snowing)",
        "(?:do i need|will i need|should i take|should i bring) (?:(?:a|an|my) )?(?:(?:big|warm) )?\(worn)",
        "(?:any chance of|will there be|is there going to be)(?: any)? \(falls)",
        "any \(falls)",
        "how (?:hot|cold|warm) (?:is it|will it be|is it going to be)",
    ].map { EnglishPattern("(?:@ )*(?:\($0))(?: outside| out there)?(?: @)*(?: (?:in|for) (?<place>[^@]+?))?(?: @)*") } + [
        // "how's it looking" alone may be about anything: a day, a place or the outside says that it is the sky
        "(?:hows|how is) it looking (?:outside|out there)(?: @)*(?: in (?<place>[^@]+?))?(?: @)*",
        "(?:hows|how is) it looking(?: @)+(?: in (?<place>[^@]+?))?(?: @)*",
        "(?:hows|how is) it looking(?: @)* in (?<place>[^@]+?)(?: @)*",
    ].map(EnglishPattern.init)

    /// Said after "in" or "for" and no place, alone or in any place of a name.
    private static let noPlaceWords: Set<String> = ["the", "my", "a", "an", "this", "that", "our", "your", "his", "her", "their", "may", "march", "in", "summer", "winter", "spring", "autumn"]
    private static let noPlaces: Set<String> = [
        "here", "there", "celsius", "fahrenheit", "degrees", "detail", "general", "english", "metric", "area", "city", "town", "office", "park", "garden", "mountains", "weekend", "car",
        "house", "bedroom", "kitchen", "fridge", "oven", "golf", "work", "school", "tennis", "football",
    ]

    private func weather(_ said: EnglishSentence, now: Date) -> Order? {
        let moment = said.moment
        guard said.text.hasPrefix("any \(EnglishSentence.time)") || !said.words.map(\.plain).starts(with: ["any"]) || said.words.contains(where: { $0.plain == EnglishSentence.time }) || said.text.hasPrefix("any chance") else { return nil }
        guard moment.clock == nil, moment.exact == nil, moment.days.isEmpty, let found = Self.weathers.lazy.compactMap({ $0.match(said.text) }).first else { return nil }
        var place: String?
        if let places = found.places("place") {
            let words = said.words[places].map(\.plain)
            guard words.count <= 3, !Self.noPlaces.contains(words.joined(separator: " ")),
                  words.allSatisfy({ $0.allSatisfy(\.isLetter) && !Self.noPlaceWords.contains($0) && !Self.telling.contains($0) && !Self.isTimeWord($0) && EnglishNumber.small(0, [$0]) == nil }) else { return nil }
            // "for running" says what the weather is for
            guard places.lowerBound == 0 || said.words[places.lowerBound - 1].plain != "for" || !words.contains(where: { $0.hasSuffix("ing") }) else { return nil }
            place = said.words[places].map { $0.said.withCapital }.joined(separator: " ")
        }
        return .weather(day: moment.day ?? calendar.startOfDay(for: now), place: place)
    }
}

/// The closed list of kinds of place, the same as in Turkish, by the words that mean each one in Britain and America.
enum EnglishPlaces {
    private static let all: [(word: String, aliases: [String])] = [
        ("pharmacy", ["chemist", "drugstore", "chemists"]), ("hospital", []), ("bank", []), ("ATM", ["cash machine", "cashpoint", "a t m"]), ("supermarket", ["grocery store"]),
        ("cafe", ["coffee shop", "café", "coffee"]), ("restaurant", []), ("pizza", ["pizza place", "pizzeria"]), ("bakery", []), ("parking", ["car park", "parking lot"]), ("gas station", ["petrol station", "petrol", "gas"]), ("bus stop", []),
        ("taxi stand", ["taxi rank"]), ("subway station", ["metro station", "tube station", "underground station"]), ("train station", ["railway station"]), ("bus station", []),
        ("airport", []), ("police station", []), ("fire station", []), ("mosque", []), ("school", []), ("university", []), ("library", []), ("gym", []),
        ("hairdresser", ["hair salon", "hairdressers"]), ("barber", ["barbers", "barber shop"]), ("hotel", []), ("cinema", ["movie theater", "movie theatre"]), ("theater", ["theatre"]),
        ("shopping mall", ["shopping centre", "shopping center", "mall"]), ("park", []), ("vet", ["veterinarian", "vets"]), ("hardware store", ["hardware shop", "diy store"]),
    ]
    private static let words = Dictionary(uniqueKeysWithValues: all.flatMap { entry in ([entry.word.lowercased()] + entry.aliases).map { ($0, entry.word) } })

    private static let lead = "(?:(?:wheres|where is|whats|what is|find me|find|im looking for|i am looking for|show me|look for|is there|are there|can you find|there is|where i can find|where can i find|tell me where|where) )?(?:(?:the|a|an|any|some|my) )?"
    private static let around = "(?:near me|near to me|nearby|near here|around here|close by|around me)"
    /// It has to be said that the nearest is meant: "where is the bank" may be about one that he knows.
    private static let asked = [
        "\(lead)(?:nearest|closest) (?<kind>[a-zé ]+?)(?: \(around))?(?: is)?",
        "\(lead)(?<kind>[a-zé ]+?) \(around)",
        "(?:where can i|where i can) (?:find|get) (?:(?:a|an|some|the) )?(?<kind>[a-zé ]+?)(?: \(around))?",
    ].map(EnglishPattern.init)

    static func kind(_ text: String) -> String? {
        return asked.lazy.compactMap { pattern -> String? in
            guard let said = pattern.match(text)?["kind"] else { return nil }
            let singular = said.hasSuffix("ies") ? String(said.dropLast(3)) + "y" : said.hasSuffix("s") ? String(said.dropLast()) : said
            return words[said] ?? words[singular]
        }.first
    }
}
