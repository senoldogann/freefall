import Foundation
import Testing

@testable import Reflex

/// Sentences that only look as if they were understood: each of these once was, or easily could be, taken for something else.
@Test(arguments: [
    // "from 12 to 1" is not twelve minutes to one
    "add lunch from 12 to 1 to my calendar", "add lunch 12 to 1 to my calendar", "schedule a meeting from 10 to 11 tomorrow", "add lunch for 10 to 15 people to my calendar at 1",
    // a time that was not understood must not end up in a title
    "remind me to call mum about 5 pm", "remind me to call mum by 5 pm", "remind me to call mum in a bit", "remind me to call mum in a few days",
    "remind me to call mum at lunch", "remind me to call mum at lunchtime", "remind me to call mum sometime tomorrow", "remind me to renew the insurance in may",
    "remind me to book the boiler service in march", "remind me to call mum on christmas eve", "remind me to water the plants in two days time",
    // no place
    "whats the weather in may", "whats the weather for running", "whats the weather for golf tomorrow",
    // five is level five to one and five percent to another
    "set the volume to 5",
    // more than today may be meant
    "show me my appointments", "show my meetings",
    // "again" points at something that was said before, and 5 is when the meeting is
    "remind me to do that again", "remind me to tell tom the meeting is at 5", "remind me to call mum first thing", "remind me to call mum this arvo",
    // a season is no place, and neither is what has another "in" in it
    "what is weather like in summer in Spain", "whats the weather like in winter",
    // said of nothing in particular, or a day that was not read
    "alarms off", "how is forecast for sales", "reminder to pay rent on the first", "add milk with honey tomorrow evening",
    // this weekend only, or a reason that says the opposite
    "set an alarm for 7 for the weekend", "thats too loud turn it up", "turn the heating up", "turn it up on the tv",
    // the calendar is no place for an alarm
    "add an alarm to my calendar at 3",
])
func looksUnderstoodButIsNot(sentence: String) {
    #expect(short(EnglishReflex(calendar: calendar).order(for: sentence, now: noon)) == "-", "\(sentence)")
}

/// What speech recognition and both sides of the ocean make of one order.
@Test(arguments: [
    ("Set an alarm for 7:30 P.M.", "alarm 2026-12-24 19:30"), ("set an alarm for 7.30 p m", "alarm 2026-12-24 19:30"), ("Set an alarm for 7pm, please.", "alarm 2026-12-24 19:00"),
    ("What’s the time?", "fact time"), ("set a twenty-five minute timer", "timer 1500"), ("wake me at a quarter past seven", "alarm 2026-12-25 07:15"),
    ("set an alarm for 12 tonight", "alarm 2026-12-25 00:00"), ("remind me to buy milk", "remind Buy milk"), ("remind me to call Mum's dentist tomorrow", "remind Call Mum's dentist 2026-12-25 09:00"),
    ("remind me to turn the heating on at 5", "remind Turn the heating on 2026-12-24 17:00"),
    ("whats the weather tomorrow in in Glasgow", "weather 2026-12-25 Glasgow"), ("where can i find an a t m", "near ATM"), ("wake me tonight at 6", "alarm 2026-12-24 18:00"),
    ("what is $100 in euros", "100 USD EUR"), ("what's 1,250 times 4", "That's 5,000."), ("whats the weather in Stoke-on-Trent", "weather 2026-12-24 Stoke On Trent"),
])
func spellings(sentence: String, expected: String) {
    #expect(short(EnglishReflex(calendar: calendar).order(for: sentence, now: noon)) == expected)
}
