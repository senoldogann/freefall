import Foundation
import Testing

@testable import Reflex

/// Every question and order that has something of his in it, said with "my", with "the" and with nothing. They are built here,
/// so that no pattern takes one of the three and not the others.
@Test(arguments: [
    ("whats {}battery at", "fact battery"), ("check {}battery", "fact battery"), ("whats {}battery percentage", "fact battery"), ("whats {}charge level", "fact battery"),
    ("whats {}ios version", "fact version"), ("whats {}free storage", "fact storage"), ("how loud is {}volume", "fact loudness"), ("how high is {}volume set", "fact loudness"),
    ("whats {}volume set to", "fact loudness"), ("what volume is {}phone on", "fact loudness"),
    ("set {}timer for 10 minutes", "timer 600"), ("start {}timer for 10 minutes", "timer 600"), ("give me 10 minutes on {}timer", "timer 600"), ("{}timer 10 minutes", "timer 600"),
    ("cancel {}timers", "silence timers"), ("turn {}timers off", "silence timers"),
    ("delete {}alarm", "silence the only one"), ("turn {}alarm off", "silence the only one"), ("delete {}alarms", "silence all"), ("turn off {}alarms", "silence all"),
    ("delete {}gym alarm", "silence gym"), ("delete {}alarm called gym", "silence gym"), ("cancel {}7 am alarm", "silence 07:00"),
    ("set {}alarm for 7 am", "alarm 2026-12-25 07:00"), ("do {}alarm for 7 am", "alarm 2026-12-25 07:00"), ("show me {}alarms", "alarms"), ("list {}alarms", "alarms"),
    ("when is {}alarm", "alarms"), ("what are {}alarms", "alarms"),
    ("set {}reminder to water the plants", "remind Water the plants"),
    ("add dentist to {}calendar tomorrow at 3", "event Dentist 2026-12-25 15:00"), ("put dentist in {}diary tomorrow at 3", "event Dentist 2026-12-25 15:00"),
    ("add to {}calendar dentist tomorrow at 3", "event Dentist 2026-12-25 15:00"),
    ("whats on {}calendar tomorrow", "agenda 2026-12-25"), ("what do i have on {}calendar today", "agenda 2026-12-24"), ("what have we got in {}diary tomorrow", "agenda 2026-12-25"),
    ("show me {}schedule", "agenda 2026-12-24"), ("do i have anything on {}calendar tomorrow", "agenda 2026-12-25"), ("anything in {}calendar tomorrow", "agenda 2026-12-25"),
    ("whats {}weather like", "weather 2026-12-24"), ("check {}forecast", "weather 2026-12-24"), ("hows {}weather looking tomorrow", "weather 2026-12-25"),
    ("turn {}volume up", "louder"), ("turn up {}volume", "louder"), ("{}volume down", "less loud"), ("set {}volume to 35 percent", "loud 35"), ("put {}sound on half", "loud 50"),
    ("mute {}sound", "loud 0"), ("make {}volume softer", "less loud"),
    ("where is {}nearest bank", "near bank"), ("find {}closest pharmacy", "near pharmacy"), ("where can i find {}nearest cash machine", "near ATM"),
])
func myTheOrNothing(sentence: String, expected: String) {
    let reflex = EnglishReflex(calendar: calendar)
    for word in ["my ", "the ", ""] {
        let said = sentence.replacing("{}", with: word)
        #expect(short(reflex.order(for: said, now: noon)) == expected, "\(said)")
    }
}
