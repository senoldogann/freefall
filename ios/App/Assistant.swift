import AVFAudio
import Foundation
import Looks
import MapKit
import Observation
import Reflex
import UIKit

/// A request of the list from before there were chats. What is left of it is taken over once (`Chats.open`).
struct Turn: Codable, Equatable {
    let id: UUID
    let request: String
    let result: String
    let hasWorked: Bool
    let date: Date
}

/// What he hears when the Mac is not there for a request.
enum Gone {
    /// One that waits longer is out of date. The clock goes on while iOS has put the app to sleep, so nothing is carried out an hour later.
    static let patience = Duration.seconds(8)
    /// One that the Mac has goes on there when the line is back. So long the app stays awake for it and calls.
    static let patienceForTheMac = Duration.seconds(120)

    static func isTooLate(since lost: ContinuousClock.Instant?, at now: ContinuousClock.Instant, wasSent: Bool) -> Bool {
        lost.map { now - $0 >= (wasSent ? patienceForTheMac : patience) } ?? false
    }

    /// Outside the line comes and goes. That a request goes on later he hears once, and `told` is the one for which he has heard it last.
    static func isNews(_ request: String?, after told: String?) -> Bool { request == nil || request != told }

    /// `wasTaken`: the Mac has said something about it, so it is certain that it came there.
    static func text(isJob: Bool, wasSent: Bool, wasTaken: Bool, hasMac: Bool) -> String {
        if isJob || wasTaken { return localized("Mac'inle bağlantı koptu. Bağlanınca kaldığım yerden sürdüreceğim.") }
        if wasSent { return localized("Mac'inle bağlantı koptu, yapıldı mı bilmiyorum. Yeniden istemeden önce yapılıp yapılmadığına bakar mısın?") }
        return hasMac ? localized("Mac'ine ulaşamadım, isteğini göndermedim. Bir daha söyle.") : localized("Bunun için Mac'in gerekiyor. Mac'inde Freefall'ı aç, telefonunu tanısın.")
    }

    /// The weather needs no Mac, so whoever has none hears what was missing here.
    static func weather(_ why: Hands.Failure?) -> String {
        why == .notAllowed(.place) ? localized("Hava durumu için konumunu alamadım. Şehir adıyla bir daha söyler misin?") : localized("Hava durumunu alamadım, nedenini bilmiyorum. Şehir adıyla bir daha söyler misin?")
    }
}

/// One conversation at a time: listen, pass it to the Mac, say what came of it.
@MainActor
@Observable
final class Assistant {
    static let shared = Assistant()

    fileprivate(set) var phase: Phase = .idle
    fileprivate(set) var heard = "" { didSet { mayRepeatHearing = false } }
    /// Only the latest partial sent through the checks in `hear` can be repeated on a new line.
    @ObservationIgnored private var mayRepeatHearing = false
    private(set) var markdown = Markdown("")
    private(set) var status: String {
        get { markdown.text }
        set { if !markdown.text.utf8.elementsEqual(newValue.utf8) { markdown = Markdown(newValue) } }
    }
    /// Steps taken for the request at hand.
    private(set) var steps = 0
    private(set) var isMacThere = false
    private(set) var planBook = PlanBook(saved: nil)
    @ObservationIgnored private var planTimeout: Task<Void, Never>?
    /// What the owner has to know about the Claude on his Mac, such as that its sign-in ends.
    private(set) var notices: [String] = []
    /// What the owner has to decide right now.
    fileprivate(set) var inquiry: Inquiry?
    /// What the Mac is doing in several steps. It goes on while the owner talks about something else.
    private(set) var job: Job?
    /// A Mac that wants to take the place of the one this phone knows.
    private(set) var newcomer: Key?
    /// Every conversation with what was said, done and told in it.
    let chats = Chats()
    /// How the last requests were done, for the picture of each.
    private(set) var trails = Trails()
    @ObservationIgnored private var lastSeen = LastSeen() { didSet { if lastSeen != oldValue { keepLastSeen() } } }
    /// How much it may do without asking.
    var trust = Trust.load() {
        didSet {
            guard trust != oldValue else { return }
            trust.save()
            link.send(.settings(WireSettings(trust, worksAlone: alone.isOn)))
        }
    }
    /// Whether he wants no Mac. Without the tunnel he cannot, also if a build from before had it switched on.
    private(set) var alone = Build.hasTunnel ? Alone.load() : .no { didSet { if alone != oldValue { alone.save(); lookAtPlans() } } }
    /// Nobody but this phone does anything: there was never a Mac, or he wants none.
    var isByItself: Bool { link.pairing == .missing || alone.isOn }

    @ObservationIgnored let link = Link()
    @ObservationIgnored private let ear = Ear()
    /// What the phone understands and does by itself. Everything else is for the Mac.
    @ObservationIgnored private let reflex = Reflex(calendar: .autoupdatingCurrent)
    @ObservationIgnored private let englishReflex = EnglishReflex(calendar: .autoupdatingCurrent)
    @ObservationIgnored let hands = Hands()
    /// What the Mac remembers about the owner.
    @ObservationIgnored let memory = Memory()
    @ObservationIgnored let brains = Brains()
    @ObservationIgnored fileprivate let mouth = Mouth()
    @ObservationIgnored private var narration = Narration()
    @ObservationIgnored fileprivate let island = Island()
    @ObservationIgnored let visitor = Visitor()
    /// Siri, while it waits for what comes of what it was told.
    @ObservationIgnored private let siri = SiriWait()
    /// Into this phone by its own tunnel, where the Mac cannot come in.
    @ObservationIgnored let ownWay = OwnWay()
    /// Where no Mac was ever paired, the agent works in this app.
    @ObservationIgnored let here = Here()
    /// What he keeps for forms and pages to sign in. Only the agent in this app is told of it, never a Mac.
    @ObservationIgnored var vault = Vault(shelf: .keychain)
    /// Why his face was not taken for the question that stands there.
    private(set) var vaultTrouble: String?
    @ObservationIgnored private var isOpeningVault = false
    /// Who thinks for it.
    @ObservationIgnored let mind = OwnMind(engine: .here, shelf: .keychain, defaults: .standard)
    @ObservationIgnored private var locked: ContinuousClock.Instant?
    /// iOS says so a moment before it is so. Asked each time and not kept from the start: this is made in `App.init`, where there is no
    /// `UIApplication` yet, and nobody answers no (OneSignal-iOS-SDK #1677). So every phone counted as locked (2026-12-26).
    private var isLocked: Bool { locked != nil || !UIApplication.shared.isProtectedDataAvailable }
    private static let timeToLock = Duration.seconds(15)
    @ObservationIgnored private var toldAddress: String?
    @ObservationIgnored private var toldPort: UInt16?
    /// What the Mac is doing, while it works.
    @ObservationIgnored private var doing: Doing?
    @ObservationIgnored private var wasOutside = false
    #if DEBUG
    /// Opens a link to this app without iOS, which refuses that to an app behind others.
    @ObservationIgnored var onRehearsal: (URL) -> Void = { _ in }
    /// What a voice says as soon as it listens on, one after the other, and whether such a talk is going on.
    @ObservationIgnored private var rehearsedTalk: [[Float]] = []
    @ObservationIgnored private var isRehearsing = false
    #endif
    @ObservationIgnored fileprivate var hearing: Task<Void, Never>?
    /// When it last began or ceased to listen.
    @ObservationIgnored private var lastTurn = ContinuousClock.now
    /// What the Mac or the agent in this app was told to do and has not reported on, as long as the app is about it.
    private var errand: Errand? { didSet { if errand == nil { lostAt = nil } } }
    /// What goes on while he is at something else, and what begins once there is room for it.
    private var behind: [RequestBehind] = []
    private var line: [InLine] = []
    /// Jobs that belong to no request of his that is under way, while something else is before him, the last one at the end: those of the agent in this app wait for him, and those of
    /// a Mac that does several at once go on, too.
    private var resting: [Job] = []
    /// Whoever works for him is the agent in this app, and no Mac.
    private var isInThisApp: Bool { alone.isOn || here.isAlone() }
    /// So many requests are done at once.
    private var atOnce: Int { isInThisApp ? Here.most : takenByMac ?? 1 }
    /// As many as the Mac on the line has said: one, if it reaches the phone only through this app. One that says nothing ends what it is at for something new.
    @ObservationIgnored private var takenByMac: Int?
    /// Whether the Mac on the line reads what he adds to a request. Nil until it has said what it can do, which comes before anything that it shows. One from before shows its plans without a word of it.
    @ObservationIgnored private var takesAttachments: Bool?
    /// Whoever has said that tells of each job under the number of its request, as the agent in this app does, and not only of one.
    private var isToldApart: Bool { takenByMac != nil && !isInThisApp }
    /// It did so on the last line. What has become a job there is asked for by its number on the next one (`keeps`), and never begun anew: he may have declined it meanwhile.
    @ObservationIgnored private var hasToldApart = false
    /// Jobs of the Mac that go on without any request of his take a place each. Where it does only one thing they stand still, perhaps until he is at home again.
    private var jobsOfMac: Int { isToldApart && atOnce > 1 ? (resting + [errand == nil ? job : nil].compactMap(\.self)).count { $0.need == nil } : 0 }
    /// The chat that he has before him. What he says in the app belongs there, also if nothing stands in it yet.
    @ObservationIgnored var chatInSight: ChatSummary.ID?
    /// Not while another app lies over it.
    private var chatBeforeHim: ChatSummary.ID? { UIApplication.shared.applicationState == .background ? nil : chatInSight }
    /// The chat in which he speaks or writes now, or in which he did last.
    private(set) var talkedIn = UUID()
    /// The number of what the phone does by itself, or tells without having been asked, in its chat.
    @ObservationIgnored private var own: String?
    /// Asks now and then whether the Mac that has it is still there.
    @ObservationIgnored private var watching: Task<Void, Never>?
    /// Whether a Mac may have it already.
    @ObservationIgnored private var wasSent = false
    /// Whether it has done or asked anything for it, so that it was surely meant for us.
    @ObservationIgnored private var wasTaken = false
    /// Since when it waits for a Mac.
    @ObservationIgnored private var lostAt: ContinuousClock.Instant?
    @ObservationIgnored private lazy var orders = Orders(file: .applicationSupportDirectory.appending(path: "orders.json")) { [link] in link.send(.note($0)) }
    /// The requests and jobs that were stopped last. A Mac that did not hear it is told again.
    @ObservationIgnored private var stopped: [String] = []
    private static let mostStopped = 50
    /// The request that the Mac has while the line to it is gone. What he says next may be about it, and its result may come later.
    private var left: [Errand] = []
    private static let mostLeft = 5
    /// What another program of the Mac has Freefall do (`mac/src/programs.rs`). It is no errand of his: nothing sends it again, nothing does it
    /// here, and nothing more is heard of it once its line has gone.
    private var guest: Guest?

    private struct Guest {
        let id: String
        let name: String
        let request: String

        func says(_ text: String) -> String { "\(name): \(text)" }
    }
    /// What was done here since without any Mac hearing of it.
    @ObservationIgnored private var unheard: [ToMac.ByItself] = []
    private static let mostUnheard = 6
    /// The result that is being told. Nothing else is shown until that is over.
    @ObservationIgnored private var telling: UUID?
    /// What is being said right now: a result, or an answer once more because the owner asked for it.
    private var reading: UUID?
    /// The opening of a long answer to this errand, as it is said while the rest is written, and its saying (`FromMac.Kind.opening`).
    @ObservationIgnored private var early: (errand: UUID?, opening: String, saying: Task<Void, Never>)?
    @ObservationIgnored private var waiting: Task<Void, Never>?
    @ObservationIgnored private var saving: Task<Void, Never>?
    /// The request at hand makes sense in every word.
    @ObservationIgnored fileprivate var isClear = false
    /// How the words so far end, counted once for each change of them, never for each poll.
    @ObservationIgnored private var closing = Closing.unknown
    /// Pauses longer than the clear path's, after which he went on: what stood there, and how long.
    @ObservationIgnored private var pauses: [(Closing, Int)] = []
    /// Stretches of voice in the sentence at hand, and the one still going on. Times only, never what was said.
    @ObservationIgnored private var voiceStretches: [(from: ContinuousClock.Instant, to: ContinuousClock.Instant)] = []
    @ObservationIgnored private var voiceSince: ContinuousClock.Instant?
    /// When the written words last changed in the sentence at hand.
    @ObservationIgnored private var lastWordAt: ContinuousClock.Instant?
    /// The pauses line of the last hand-over, held while a voice again could still be heard where listening goes on
    /// after the answer. Where the microphone is paused nobody hears one, and the number is left out, not listened for.
    @ObservationIgnored private var pausesLine: (line: String, handedAt: ContinuousClock.Instant)?
    /// The microphone is open after an answer, which stays on the screen until he says something.
    private(set) var isListeningOn = false
    /// The request at hand was said and not written.
    @ObservationIgnored private var wasSpoken = false
    /// How often he has gone on speaking after an answer since he called. Not 0: the request at hand came without a call.
    @ObservationIgnored private var followUps = 0
    /// How many of the last ones came to nothing or were not said to us, and when the last answer that was his had been said.
    @ObservationIgnored private var inVain = 0
    @ObservationIgnored private var answeredAt = ContinuousClock.now
    @ObservationIgnored private var isLookingBehind = false
    /// He called with a phrase and not with a button. iOS hears it in other talk, too.
    @ObservationIgnored private var byPhrase = false
    /// When the first word of one came, until it is handed over.
    @ObservationIgnored private var followUpBegan: ContinuousClock.Instant?
    /// What stood there before it, for when it was none.
    @ObservationIgnored private var lastAnswer: (phase: Phase, heard: String, status: String)?

    /// A question that only this phone waits for, which one it is, and for which request. Where that goes on behind something else, its question waits there, too.
    @ObservationIgnored private var deciding: (id: UUID, request: String?, before: String, isBeforeHim: Bool, waiting: CheckedContinuation<Bool?, Never>)?
    /// The phone itself asks him what stands before him.
    private var isDecidingBeforeHim: Bool { deciding?.isBeforeHim == true }
    /// The request whose order is being carried out. It may go on behind another one.
    @TaskLocal private static var orderedFor: String?
    /// A phone that slept needs a moment until its Mac is back.
    private static let timeToReachMac = Duration.seconds(8)
    private static let timeToCallAgain = Duration.seconds(3)

    var level: Float { ear.level }

    /// 1 is the top of the jump, 0 the ground. The way down is known only of a job. Otherwise every step takes a third of what is
    /// left.
    var altitude: Double {
        switch phase {
        case .idle, .landed: 0
        case .listening: 1
        case .working, .asking: shownJob?.altitude ?? 0.92 * pow(0.68, Double(steps))
        case .failed: 0.5
        }
    }

    private init() {
        openChats()
        hands.people.ask = { [weak self] in await self?.decide($0, until: $1) }
        hands.people.request = { Self.orderedFor }
        hands.people.isWanted = { [weak self] in self?.isUnderWay($0) ?? false }
        hands.people.onNote = { [link] in link.send(.note($0)) }
        hands.arrivals.ask = { [weak self] in await self?.decide($0, until: $1) }
        hands.arrivals.onNote = { [link] in link.send(.note($0)) }
        hands.arrivals.onArrival = { [weak self] in self?.arrived() }
        hands.arrivals.plansNeeding = { [weak self] in self?.plansNeeding($0) ?? 0 }
        showLastSeen()
        link.onMessage = { [weak self] message in
            guard let self else { return }
            guard self.alone.isOn else { return self.take(message) }
            switch message.type {
            case .leaving: self.alone = Alone(isOn: true, hasMacHeard: true, isLeftBehind: message.isLeftBehind)
            // for somebody who wants a Mac. What it has just carried out, or asks while it ends that, is heard all the same
            case .job, .notices: break
            default: self.take(message)
            }
        }
        link.onWork = { [weak self] origin, id, op in self?.work(id, op, from: origin) }
        link.onLearned = { [weak self] origin, line in
            guard let self else { return }
            Task { if let reply = await self.here.learned(line) { self.link.answer(learned: reply, from: origin) } }
        }
        link.onIntroduction = { [weak self] record in
            guard let self else { return }
            let pairing = self.link.pairingID
            self.ownWay.introduce(record) { [weak self] in self?.link.pairingID == pairing }
        }
        link.onChange = { [weak self] in self?.macCame($0) }
        link.onReplacement = { [weak self] in self?.pairingChanged() }
        ownWay.onChange = { [weak self] in self?.ownWayChanged() }
        here.onMessage = { [weak self] message in
            self?.take(message)
            // one may have been planned, taken away or begun
            if [.done, .answer, .failed, .rests].contains(message.type) { self?.lookAtPlans() }
        }
        bell.onTouch = { [weak self] in self?.startTouched($0) }
        here.onKnown = { [weak self] in self?.isUnderstood($0) }
        // one that was told to go may still be in the phone
        here.isAlone = { [weak self] in self.map { $0.isByItself && !$0.link.isConnected } ?? false }
        link.isLeftAlone = { [weak self] in self.map { $0.alone.isOn && $0.alone.hasMacHeard } ?? false }
        here.isReady = { [weak self] in self?.canWork == true }
        here.work = { [ownWay] in await ownWay.work($0) }
        here.apps = { [ownWay] in await ownWay.apps() }
        here.place = { try BookPlace.open(folder: .applicationSupportDirectory.appending(path: "Agent"), entry: .keychain) }
        here.thinker = { [mind] in mind.prepare() }
        here.vault = { [weak self] in
            self?.vault.look()
            return self?.vault.wire ?? []
        }
        here.take = { [weak self] in self?.vault.take($0, of: $1, for: $2) }
        here.onEnd = { [weak self] in self?.vault.close(after: $0) }
        vault.onNote = { [link] in link.send(.note($0)) }
        chats.onNote = { [link] in link.send(.note($0)) }
        hands.arrivals.start()
        mind.onDrop = { [weak self] in self?.stopHere() }
        mind.openBook = { [here] in here.openBook() }
        here.onNote = { [link] in link.send(.note($0)) }
        ownWay.onStanding = { [link] in link.send(.note("own way: \($0.rawValue)")) }
        memory.onCorrection = { [weak self] correction in
            guard let self else { return }
            if self.here.isAlone() {
                Task { if let message = await self.here.correct(correction) { self.take(message) } }
            } else {
                self.link.send(.memory(correction))
            }
        }
        brains.onWish = { [weak self] in self?.link.send(.brain($0)) }
        mouth.onNote = { [link] in link.send(.note($0)) }
        // Only what another app interrupts has this context: our own closing has none, nor what iOS tells an app late that it had put to sleep
        // (AVAudioSession.h, iOS 27; research_notes/2026-12-27-interruptions.md)
        NotificationCenter.default.addObserver(forName: AVAudioSession.didBecomeInactiveNotification, object: nil, queue: .main) { [weak self] note in
            let context = note.userInfo?[AVAudioSession.deactivationContextKey] as? AVAudioSession.DeactivationContext
            guard context?.interruptionContext != nil else { return }
            MainActor.assumeIsolated { self?.cutOff(by: "another app has the sound") }
        }
        NotificationCenter.default.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] note in
            // opening the microphone changes the way of the sound by itself, with AirPods above all, so only a device that is gone counts
            let reason = (note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt).flatMap(AVAudioSession.RouteChangeReason.init)
            guard reason == .oldDeviceUnavailable else { return }
            MainActor.assumeIsolated { self?.cutOff(by: "headphones are gone") }
        }
        // when the first of them comes iOS may still say that it is open
        for (name, isLocked) in [(UIApplication.protectedDataWillBecomeUnavailableNotification, true), (UIApplication.protectedDataDidBecomeAvailableNotification, false)] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    self?.locked = isLocked ? .now : nil
                    // iOS may have started the app before anybody had unlocked the phone, and until then the Keychain says nothing
                    if !isLocked {
                        self?.mind.look()
                        self?.openChats()
                    }
                    // whoever finds the locked phone must not agree to what its owner was asked
                    if isLocked, let self, self.isAskedHere, self.phase == .asking { self.reply(false) }
                    // what nobody called for is not heard to its end then
                    if isLocked, let self, self.isListeningOn || self.phase == .listening && self.followUps > 0 { self.cutOff(by: "the lock") }
                    if isLocked {
                        self?.vault.close()
                        self?.vault.shut()
                    }
                    self?.link.send(.note("iOS says that it is \(isLocked ? "about to be locked" : "open"), its lock state is \(LockState.raw.map(String.init) ?? "not told")"))
                    self?.ownWayChanged()
                }
            }
        }
    }

    private var talk: Talk {
        if isListeningOn { return .listeningOn }
        switch phase {
        case .listening: return .listening
        case .working, .asking: return .working
        case .idle, .landed, .failed: return telling != nil || reading != nil ? .speaking : .idle
        }
    }

    /// A call, an alarm, Siri or a recording of another app came in between, the headphones are gone, or the phone was locked.
    private func cutOff(by what: String) {
        let cut = talk.whenCutOff
        if cut != .nothing { link.send(.note("cut off, \(what): \(cut)")) }
        switch cut {
        case .nothing: return
        case .unspoken: mouth.hush()
        case .silenced:
            fallSilent()
            // the island says no longer that it listens
            show(phase, status)
            rest(for: Self.timeToRead)
        case .dropped:
            fallSilent()
            Task { await ear.finish() }
            // nobody knows whether that was for us
            if followUps > 0 { return dropFollowUp() }
            (heard, lastTurn) = ("", .now)
            if returnToJob() { return }
            mouth.breatheOut()
            show(.failed, localized("Sözlerini alamadım, yarıda kaldı. Bir daha söyler misin?"))
            island.end(after: Self.timeToRead)
        }
    }

    /// Lets the Mac in. Call whenever the app comes to life.
    func wake() {
        openChats()
        if let since = locked, ContinuousClock.now - since > Self.timeToLock, UIApplication.shared.isProtectedDataAvailable {
            locked = nil
            ownWayChanged()
        }
        // whoever looks at the app in the middle of something must not end it
        if errand != nil || guest != nil || !behind.isEmpty, link.isConnected { link.seeWhetherItIsThere() } else { link.open() }
        ownWay.look()
    }

    /// Call when the app has come to the front.
    func cameToFront() {
        if locked != nil, UIApplication.shared.isProtectedDataAvailable {
            locked = nil
            ownWayChanged()
        }
        wake()
        hands.visits.goOn()
        showWaiting()
        lookAtPlans()
    }

    /// Runs for as long as the app is in front. A Mac that did not hear the first call, because it was just starting or the network was
    /// changing, would otherwise stay away until the owner speaks or opens the app again (2026-12-26).
    func keepCalling() async {
        while !Task.isCancelled {
            try? await Task.sleep(for: Self.timeToCallAgain)
            if !Task.isCancelled, !link.isConnected { link.open() }
        }
    }

    /// Call when the owner chose another look, or when the app turned light or dark.
    func changeOutfit() { island.change(into: Wardrobe.outfit) }

    /// Call when the app is on the screen for the first time.
    func prepare() async { await ear.prepare() }

    /// He calls, from wherever he is.
    func listen() async throws { try await listen(in: nil) }

    /// Returns as soon as the microphone is open; the rest happens by itself. Asked again, it stops waiting for more. `chat`: he has pressed the key in that one.
    func listen(in chat: ChatSummary.ID?) async throws {
        if phase == .listening, !isCalledAgain { return await endSentence() }
        makeRoom(for: chat)
        // whoever calls again begins anew: what was heard since the answer is his call. The turn is his at once, or a second press would begin it again
        let last = isCalledAgain ? hearing : nil
        let isStillOpen = isCalledAgain
        isListeningOn = false
        turnToOwner()
        wasSpoken = true
        sayThatHeMaySpeak()
        let turn = lastTurn
        do {
            guard island.isShown || UIApplication.shared.applicationState != .background else { throw Ear.Failure.unseen }
            if isStillOpen {
                last?.cancel()
                await last?.value
                await ear.dropWords()
            }
            guard turn == lastTurn, phase == .listening else { return }
            let words = try await openMicrophone()
            // the owner can change his mind while it opens, and then change it back. Whoever writes instead wants no microphone
            guard turn == lastTurn else { return phase == .listening ? () : await ear.finish() }
            guard phase == .listening else { return await giveUp() }
            follow(words, for: Ending.patience)
            Timing.mark("listening")
            Nudge.listens()
            Mouth.announceWhileListening(Phase.listening.title)
            openIsland()
            link.send(.note("listening, app is \(Self.place)"))
        } catch {
            link.send(.note("not listening, app is \(Self.place): \(error)"))
            await giveUp()
            throw error
        }
    }

    /// The chat that he has chosen for what he says, by its key or because he looks at it.
    @ObservationIgnored private var chosenChat: ChatSummary.ID?
    @ObservationIgnored private var isChosenByKey = false

    /// What is at hand goes on behind what he says now, and this is the chat to which that belongs: the one whose key he has pressed, or the one that asks him something,
    /// or the one he looks at.
    private func makeRoom(for chat: ChatSummary.ID?) {
        let asking = phase == .asking ? (asker ?? errand?.id.uuidString).flatMap(chats.chat(of:)) : nil
        stepBack()
        (chosenChat, isChosenByKey) = (chat ?? chatBeforeHim, chat != nil)
        talkedIn = chat ?? asking ?? chosenChat ?? TalkedOf.chat(after: chats.all.first, at: .now) ?? UUID()
    }

    /// Once he is listened to behind another app. iOS holds an alert back while our own app is in front, so a visit has to be over first.
    func openIsland() {
        guard phase == .listening, hearing != nil, !isListeningOn, UIApplication.shared.applicationState == .background else { return }
        island.open()
    }

    /// Nothing more will be said.
    func endSentence() async {
        // a microphone that is closed while it opens leaves the app deaf
        if hearing != nil { await ear.pause() }
    }

    /// What a press on a button of the phone means now.
    var press: Press {
        let meaning = Press.meaning(isListening: phase == .listening, hasWords: !heard.isEmpty, after: .now - lastTurn)
        // silence may have ended the sentence a moment before the press that was to do so
        return isCalledAgain && !(isListeningOn && meaning == .nothing) ? .begin : meaning
    }

    /// A press on a button that leaves the app where it is.
    func pressBehindOthers() async throws {
        switch press {
        case .begin:
            Timing.begin("a button behind other apps")
            lookBehind()
            try await listenBehindOthers()
        case .end:
            link.send(.note("a press ended the sentence"))
            await endSentence()
        case .nothing: link.send(.note("a press was ignored"))
        }
    }

    /// iOS often opens no microphone here, and then this app has to come forward for a moment. The tunnel brings back the app that it has read last, so it reads the one
    /// he is in before that: he went on by himself since the last request, and was thrown into an app of hours ago (his complaint of 2026-12-29).
    func lookBehind() {
        guard here.isAlone(), here.isReady() else { return }
        isLookingBehind = true
        Task {
            _ = await here.work(#"{"op":"read_front","skeleton":[],"asks_for_code":false,"until":{"until":"now"}}"#)
            isLookingBehind = false
        }
    }

    /// A button has just brought this app forward. The tunnel knows only the app that it has read last, and he may have gone on by himself since. Whoever is asked to
    /// bring one back waits for this. The Mac sees by itself who is in front, unless it comes in by the tunnel.
    func lookWhoIsCovered() {
        guard canWork, isByItself || link.isCall else { return }
        Task { _ = await ownWay.work(#"{"op":"look_behind"}"#) }
    }

    /// Before this app comes forward. A reader that hangs must not keep him waiting.
    func hasLookedBehind() async {
        // by the clock and not by the number of naps: on a phone that is busy each of them takes longer
        let latest = ContinuousClock.now + .milliseconds(800)
        while isLookingBehind, ContinuousClock.now < latest { try? await Task.sleep(for: .milliseconds(20)) }
    }

    static let hearsPhraseKey = "hearsPhrase"

    /// In a room full of talk iOS hears his phrase again and again, and he can switch it off.
    var hearsPhrase: Bool { UserDefaults.standard.object(forKey: Self.hearsPhraseKey) as? Bool ?? true }

    /// What began just now was not a press on a button.
    func wasCalledByPhrase() { if phase == .listening { byPhrase = true } }

    /// He called from another app, and nobody listens to him. He feels it, and the island says why.
    func tellWhyNot(_ error: any Error) {
        guard !phase.isBusy else { return }
        Nudge.failed()
        show(.failed, Self.reason(for: error))
        Mouth.announce(status)
        island.end(after: Self.timeToRead)
    }

    /// Listens after a press on a button of the phone. The app is behind others then or soon will be, and there the island has
    /// to show that it listens.
    func listenBehindOthers() async throws {
        // a second button may have been quicker
        if phase != .listening || isCalledAgain { try await listen() }
        // that one may still be opening the microphone, and an app that has just come to the front may not show an island yet
        for _ in 0..<10 where phase == .listening && (hearing == nil || !island.isShown) {
            island.show(IslandState(phase: .listening, text: heard, altitude: altitude, inquiry: nil, outfit: Wardrobe.outfit, doing: nil))
            try? await Task.sleep(for: .milliseconds(100))
        }
        guard phase != .listening || island.isShown else {
            await giveUp()
            throw Ear.Failure.unseen
        }
    }

    /// iOS ends an app whose button returns while the audio is still open and no island is shown.
    private func giveUp() async {
        tellTimes()
        stop()
        await mouth.finishClosing()
    }

    private func tellTimes() {
        if let times = Timing.end() { link.send(.note(times)) }
    }

    /// Why it does not listen, in words for the owner.
    static func reason(for error: any Error) -> String {
        (error as? Ear.Failure).map(\.text) ?? localized("Sözlerini alamadım, yarıda kaldı. Bir daha söyler misin?")
    }

    func explain(_ error: any Error) { status = Self.reason(for: error) }

    /// Whether anybody can bring another app to the front: a Mac that is in the phone, or the phone's own tunnel.
    var isScreenInReach: Bool { isByItself ? canWork : isMacThere && (!link.isCall || canWork) }

    /// Whether the phone's own tunnel can do anything now. Whoever holds a locked phone is not let in by this way either.
    private var canWork: Bool { ownWay.isReady && !isLocked }

    /// The phone's own tunnel is open or gone, or the phone was locked, or it has come or gone outside.
    private func ownWayChanged() {
        link.isIntroduced = ownWay.state.isIntroduced
        let port = ownWay.state.port
        if let address = ownWay.state.address, address != toldAddress || port != toldPort {
            // whoever came in by the address from before does not hear this any more
            if address != toldAddress { link.open() }
            (toldAddress, toldPort) = (address, port)
            link.send(.place(address, port: port))
        }
        // the line of a Mac that was in the phone may have died with the Wi-Fi, without a word
        let hasGoneOut = ownWay.state.isShutOut && !wasOutside
        wasOutside = ownWay.state.isShutOut
        if hasGoneOut, !link.isCall { link.open() }
        link.tell(isReady: canWork, isOutside: ownWay.state.isShutOut, apps: nil)
        // a Mac that is told to leave hears nothing after it, and the diary is told once. It is called up again in a moment
        let willLeave = !link.isCall && canWork && ownWay.state.isShutOut
        if link.isConnected, !willLeave { tellDiary() }
        guard link.isCall, canWork, !link.hasToldApps else { return }
        // they take a while, and it may have changed again by then
        let pairing = link.pairingID
        Task {
            if let apps = await ownWay.apps(), link.pairingID == pairing, link.isCall {
                link.tell(isReady: canWork, isOutside: ownWay.state.isShutOut, apps: apps)
            }
        }
    }

    /// What became of the tunnel since the last time, for the log of the Mac.
    func tellDiary() {
        let pairing = link.pairingID
        Task {
            let diary = await ownWay.diary()
            guard link.pairingID == pairing else { return }
            for line in diary { link.send(.note("tunnel: \(line)")) }
        }
    }

    #if DEBUG
    /// Asks the phone what the private interfaces allow, and tells every line as it is found.
    func tellProbe() {
        let pairing = link.pairingID
        Task.detached(priority: .userInitiated) {
            PrivateProbe.run { line in
                Task { @MainActor in
                    guard Assistant.shared.link.pairingID == pairing else { return }
                    Assistant.shared.link.send(.note("probe: \(line)"))
                }
            }
        }
    }
    #endif

    private func work(_ id: Int, _ op: String, from origin: UUID) {
        Task {
            guard link.serves(origin) else { return }
            let reply = canWork ? await ownWay.work(op) : #"{"kind":"error","text":"the phone is locked, and only its owner can open it"}"#
            link.answer(id, with: reply, from: origin)
        }
    }

    /// The Mac knows which app was in front before this one.
    func stepAside() {
        guard isByItself else { return link.send(.stepAside) }
        Task { _ = await ownWay.work(#"{"op":"bring_back"}"#) }
    }

    /// Whoever speaks again does not want to hear the rest of the last answer.
    func turnToOwner() {
        dismissGuest()
        here.stopRecount()
        wake()
        lastTurn = .now
        fallSilent()
        (followUps, inVain, followUpBegan, wasSpoken, byPhrase) = (0, 0, nil, false, false)
        #if DEBUG
        isRehearsing = false
        #endif
        here.forget()
        (heard, own) = ("", nil)
        show(.listening, "")
    }

    fileprivate func openMicrophone() async throws -> AsyncThrowingStream<String, any Error> {
        await mouth.finishClosing()
        if UIApplication.shared.applicationState == .background { await mouth.makeWay() }
        let words = try await ear.listen()
        mouth.getReady()
        return words
    }

    var isPaired: Bool { link.isPaired }

    /// Pauses a plan, lets it go on, takes it away or has it done now, on whoever keeps it. False: it does not stand there any more as he saw it, or nobody can do that now.
    func change(_ plan: Plan, _ kind: PlanChange.Kind) -> Bool {
        if isByItself { return changeHere(plan, kind) }
        let wanted = PlanChange(plan: plan, kind: kind)
        guard planBook.ask(wanted) else { return false }
        link.send(.plan(wanted))
        planTimeout?.cancel()
        planTimeout = Task { [weak self] in
            guard (try? await Task.sleep(for: Self.timeToReachMac)) != nil else { return }
            self?.planBook.timedOut()
        }
        return true
    }

    // MARK: the plans of this phone

    /// What this phone has planned by itself. Nil while a Mac does that.
    private(set) var phonePlans: KeptPlans?
    /// Whether iOS may say that a time has come.
    private(set) var canTellPlans = true
    @ObservationIgnored private let bell = PlanBell()
    /// One change of what iOS announces after the other.
    @ObservationIgnored private var ringing: Task<Void, Never>?

    /// Reads them anew and has iOS announce just these. While a Mac is wanted nothing is announced.
    func lookAtPlans() {
        // the engine takes them only between requests, and keeps what comes due by them
        var crossed: [Arrival] = []
        if isByItself { crossed = hands.arrivals.waiting.filter { here.reached($0) } }
        for arrival in crossed { hands.arrivals.told(arrival) }
        let plans = isByItself ? here.plans() : nil
        phonePlans = plans
        if let plans { hands.arrivals.watch(plans.plans.compactMap(\.plan.watch)) }
        // a phone that is still locked after a start gives nothing to read, and then all of it stays as it was
        guard plans != nil || !isByItself else { return }
        let before = ringing
        ringing = Task {
            await before?.value
            let rows = plans?.plans ?? []
            if !rows.isEmpty, UIApplication.shared.applicationState == .active, await bell.leave() == .notAsked { _ = await bell.ask() }
            canTellPlans = await bell.leave() == .given
            let (alerts, left) = PlanAlert.all(for: rows)
            if !left.isEmpty { link.send(.note("iOS has no room to announce \(left.count) plans")) }
            do { try await bell.set(alerts) } catch { link.send(.note("iOS does not announce the plans: \(error)")) }
            await bell.clear(but: Set((plans?.due ?? []).map(\.plan)))
            let arrived = rows.filter { row in row.plan.watch.map { watch in crossed.contains { $0.place == watch.place && $0.edge == watch.edge } } ?? false }
            for due in plans?.due ?? [] where arrived.contains(where: { $0.id == due.plan }) {
                do { try await bell.say(plan: due.plan) } catch { link.send(.note("iOS does not announce a plan: \(error)")) }
            }
        }
    }

    /// The places of his that the phone keeps. None while they cannot be read.
    var savedPlaces: [SavedPlace] {
        (hands.arrivals.known ?? []).map { SavedPlace(id: $0, name: Arrivals.called($0).capitalizedFirst) }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    /// How many plans wait for this place, those of this phone and those of the Mac.
    func plansNeeding(_ place: String) -> Int {
        Watched.count(of: place, in: (phonePlans?.plans ?? []).compactMap(\.plan.watch) + planBook.rows.compactMap(\.watch))
    }

    /// So long the app stays awake to say that he has arrived. iOS gives about half a minute.
    private static let timeToSayArrival = Duration.seconds(20)

    /// iOS may have started the app for this, on a locked phone, and ends it again soon.
    private func arrived() {
        let time = UIApplication.shared.beginBackgroundTask()
        Task {
            defer { UIApplication.shared.endBackgroundTask(time) }
            if isByItself {
                lookAtPlans()
                await ringing?.value
                return
            }
            let start = ContinuousClock.now
            while !link.isConnected, ContinuousClock.now - start < Self.timeToSayArrival {
                link.open()
                try? await Task.sleep(for: .milliseconds(700))
            }
            tellArrivals()
            // so that it is on its way before iOS stops the app
            try? await Task.sleep(for: .seconds(2))
        }
    }

    /// The Mac begins what is due by it. It is said again on every new line for two days, and the Mac takes it once: a line may break with it.
    private func tellArrivals() {
        guard !isByItself, link.isConnected else { return }
        for arrival in hands.arrivals.waiting {
            let ago = UInt32(max(0, Date.now.timeIntervalSince(arrival.at)).rounded(.up))
            link.send(.reached(Watched(place: arrival.place, edge: arrival.edge), ago: ago))
        }
    }

    /// Asks iOS for leave to announce them. False if he has said no before: then only the settings of iOS help.
    func allowPlans() async -> Bool {
        guard await bell.leave() == .notAsked else { return false }
        canTellPlans = await bell.ask()
        return true
    }

    private func changeHere(_ plan: Plan, _ kind: PlanChange.Kind) -> Bool {
        if kind == .run { return start(.now(plan), plan.task) }
        defer { lookAtPlans() }
        return here.change(plan, kind)
    }

    /// He has touched what iOS said about this plan.
    private func startTouched(_ plan: Int) {
        Task {
            // iOS may have started the app with that, and the tunnel is still being asked how it is
            let start = ContinuousClock.now
            while !canWork, ContinuousClock.now - start < .seconds(5) { try? await Task.sleep(for: .milliseconds(100)) }
            lookAtPlans()
            if let due = phonePlans?.due.first(where: { $0.plan == plan }) { return startPlan(due.time) }
            guard isByItself, !phase.isBusy else { return }
            turnToOwner()
            let message: String
            switch KeptPlans.touchStatus(plan, in: phonePlans) {
            case .unreadable: message = localized("Planlarını şu an okuyamıyorum.")
            case .uncertain: message = localized("Bu plan başlamıştı, nasıl bittiğini bilmiyorum.")
            case .missed: message = localized("Bu planın yapılmadığı bir zaman var, Planlananlar'da yazıyor.")
            case .notPending: message = localized("Bu planın şu an bekleyen bir zamanı yok.")
            case .notFound: message = localized("Bu planı bulamadım.")
            }
            finish(.failed, message)
        }
    }

    /// Does a plan whose time has come.
    func startPlan(_ time: KeptPlans.Time) {
        guard let task = phonePlans?.plans.first(where: { $0.id == time.plan })?.plan.task else { return }
        _ = start(.due(time, task: task), task)
    }

    /// False: something else is under way.
    private func start(_ plan: KeptPlans.Start, _ task: String) -> Bool {
        // a job that waits for him goes on waiting
        guard !phase.isBusy || isRestingHere else { return false }
        turnToOwner()
        talkedIn = UUID()
        ear.release()
        heard = task
        hands.people.hear([task])
        hands.beginRequest()
        begin(Errand(text: task, plan: plan), saying: task)
        return true
    }

    static let needsPhone = localized("Ekler yalnızca Mac olmadan çalışırken kullanılabilir.")
    static let tooLarge = localized("Eklediklerin Mac'ine göndermek için fazla büyük. Daha azını ekleyip yeniden dene.")

    func ask(_ request: String) { ask(request, with: nil, in: chatBeforeHim ?? UUID()) }

    /// What he has written in a chat: an answer to what it asks, something for what is under way in it, or a request of its own.
    func write(_ words: String, with attachment: Attachment?, in chat: ChatSummary.ID) {
        let words = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return }
        if attachment == nil, chats.book(of: chat).question != nil { return answer(inWords: words, in: chat) }
        if attachment == nil, let request = chats.request(in: chat) { return add(words, to: request) }
        ask(words, with: attachment, in: chat)
    }

    func ask(_ request: String, with attachment: Attachment?, in chat: ChatSummary.ID) {
        let request = request.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !request.isEmpty else { return }
        stepBack()
        // one thing at a time in each chat
        let chat = chats.request(in: chat) == nil ? chat : UUID()
        turnToOwner()
        talkedIn = chat
        // whoever writes does not want to be heard
        ear.release()
        mouth.holdBreath()
        heard = request
        guard let attachment else { return handOver() }
        // what was added only somebody who thinks can use
        steps = 0
        hands.people.hear([request])
        hands.beginRequest()
        var question = Errand(text: request, isCalled: true, byPhrase: false)
        question.attachment = attachment
        begin(question, saying: request)
    }

    /// He has something to say to what is under way. It ends nothing.
    private func add(_ words: String, to request: String) {
        chats.said(request, words)
        // nobody has begun with it yet
        if let at = line.firstIndex(where: { $0.id == request }) {
            chats.heard(request, 1)
            return line[at].errand.text += "\n" + words
        }
        send(.say(request, words), about: request)
    }

    /// Longer than a request waits for a Mac, so that Siri can say that there is none.
    private static let timeForSiri = Gone.patience + .seconds(2)
    /// iOS may have started the app for Siri, and then the tunnel is still being asked how it is.
    private static let timeToFindTunnel = Duration.seconds(5)

    /// A request like a typed one, whose answer Siri says.
    func askForSiri(_ request: String) async -> SiriReply {
        let start = ContinuousClock.now
        while isByItself, !isLocked, !canWork, order(for: request) == nil, ContinuousClock.now - start < Self.timeToFindTunnel {
            try? await Task.sleep(for: .milliseconds(100))
        }
        // nothing may come between this and `ask`
        if let refusal = SiriDoor(phase: phase, isLocked: isLocked, trust: trust.current(at: .now), order: order(for: request)).refusal { return refusal }
        link.send(.note("told through Siri, app is \(Self.place)"))
        return await siri.reply(for: Self.timeForSiri) { ask(request) }
    }

    /// Lets a voice say who it is, for whoever is choosing one, and returns when it is silent again.
    func introduce(_ voice: Voice) async {
        guard !phase.isBusy else { return }
        fallSilent()
        ear.release()
        island.end(after: .zero)
        let saying = Task {
            // the one before may just have been stopped
            await mouth.finishClosing()
            guard !Task.isCancelled else { return }
            await mouth.say(said("Merhaba, ben \(voice.name). Söyle, hemen yapayım.", "Hello, this is how I sound. Tell me, and I'll do it right away."), as: voice)
            guard !Task.isCancelled else { return }
            mouth.breatheOut()
        }
        hearing = saying
        await saying.value
    }

    /// He has heard enough of it.
    func stopIntroducing() {
        guard !phase.isBusy else { return }
        fallSilent()
        mouth.breatheOut()
    }

    /// Whether what came of the last request is being said.
    var isReading: Bool { reading != nil }

    /// Whether this answer is about the places that were found last.
    func hasPlaces(in answer: String) -> Bool { hands.places.found?.answer == answer }

    /// All of them at once: which one he goes to he sees there.
    func showOnMap() {
        guard let found = hands.places.found else { return }
        hush()
        MKMapItem.openMaps(with: found.items)
    }

    /// Says an answer once more, also for whoever has the voice switched off.
    func readAloud(_ answer: String) {
        guard !phase.isBusy, !isReading else { return }
        fallSilent()
        ear.release()
        // the island may just have said that it listens
        show(.landed, answer)
        let id = UUID()
        reading = id
        hearing = Task {
            await mouth.finishClosing()
            // whatever came since has a voice of its own, and may still need the loudspeaker
            guard !Task.isCancelled else { return }
            await mouth.say(markdown.aloud, as: Voice.chosen)
            guard !Task.isCancelled, reading == id else { return }
            reading = nil
            rest(for: Self.timeToRead)
        }
    }

    /// He has heard enough. What waits for the end of the answer goes on.
    func hush() {
        mouth.hush()
        // an answer that is said once more may not have begun yet, and would begin after this
        guard telling == nil, reading != nil else { return }
        fallSilent()
        rest(for: Self.timeToRead)
    }

    /// Nothing that was being said or waited to be said is said any more.
    private func fallSilent() {
        endDecision()
        if isListeningOn {
            isListeningOn = false
            Task { [hearing] in await endListeningOn(hearing) }
        }
        hearing?.cancel()
        (hearing, telling, reading) = (nil, nil, nil)
        mouth.hush()
    }

    static let listensOnKey = "listensOn"
    private static var listensOn: Bool { UserDefaults.standard.object(forKey: listensOnKey) as? Bool ?? true }

    private var followUp: FollowUp {
        FollowUp(
            isWanted: Self.listensOn, wasSpoken: wasSpoken, count: followUps, inVain: inVain, hasJob: job != nil || !behind.isEmpty || !line.isEmpty, isLocked: isLocked,
            isJudgeThere: link.isConnected || (isByItself && canWork && mind.canThink), isOtherSoundPlaying: AVAudioSession.sharedInstance().isOtherAudioPlaying
        )
    }

    /// What came of his request is said. He may go on without calling again.
    private func listenOn(orRestFor time: Duration) async {
        answeredAt = .now
        await listenOn(for: FollowUp.patience, orRestFor: time)
    }

    /// What was said now was not for us, or nothing was heard any more. He may still go on, for as long as he had left.
    private func listenFurther(after said: String) {
        guard let left = FollowUp.left(after: .now - answeredAt, said: said) else { return rest(for: Self.timeToRead) }
        hearing = Task { await listenOn(for: left, orRestFor: Self.timeToRead) }
    }

    private func listenOn(for patience: Duration, orRestFor time: Duration) async {
        // behind other apps iOS ends whoever records without an island
        guard followUp.isDue, island.isShown || UIApplication.shared.applicationState == .active else { return rest(for: time) }
        isListeningOn = true
        #if DEBUG
        if !rehearsedTalk.isEmpty { ear.rehearsal = (rehearsedTalk.removeFirst(), { [link] in link.send(.note("last word said")) }) }
        #endif
        do {
            let words = try await ear.listenOn()
            guard !Task.isCancelled else { return await ear.finish() }
            link.send(.note("listens on for \(Int(patience / .seconds(1))) s, app is \(Self.place)"))
            island.show(IslandState(phase: .listening, text: markdown.opening, altitude: altitude, inquiry: nil, outfit: Wardrobe.outfit, doing: nil))
            follow(words, for: patience)
            Mouth.announceWhileListening(Phase.listening.title)
        } catch {
            guard !Task.isCancelled else { return }
            link.send(.note("does not listen on, app is \(Self.place): \(error)"))
            isListeningOn = false
            rest(for: time)
        }
    }

    /// He calls, although he could have gone on speaking.
    private var isCalledAgain: Bool {
        guard phase == .listening else { return isListeningOn }
        let isCall = followUpBegan.map { FollowUp.isCall(heard, after: .now - $0) } ?? false
        return isListeningOn || isCall || Press.meaning(isListening: true, hasWords: !heard.isEmpty, after: .now - lastTurn) == .begin
    }

    /// `last` may still be opening the microphone, and one that is closed meanwhile leaves the app deaf.
    private func endListeningOn(_ last: Task<Void, Never>?) async {
        last?.cancel()
        await last?.value
        await ear.hangUp()
    }

    /// He has begun to speak after an answer, which makes way for his words.
    private func takeUp() {
        isListeningOn = false
        lastAnswer = (phase, heard, status)
        (wasSpoken, followUps, followUpBegan, heard) = (true, followUps + 1, .now, "")
        lastTurn = .now
        sayThatHeMaySpeak()
        show(.listening, "")
    }

    /// That was no request: a thank-you, or not meant for us. What he had before him is there again.
    private func giveBack() {
        if let lastAnswer {
            heard = lastAnswer.heard
            show(lastAnswer.phase, lastAnswer.status)
        }
        (lastAnswer, followUpBegan) = (nil, nil)
    }

    /// iOS heard his phrase in talk that was not for us.
    func leaveAlone() {
        ear.release()
        mouth.breatheOut()
        show(.idle, "")
        island.end(after: .zero)
    }

    /// Nobody can judge whether this was said to us, so nothing is said about it either.
    private func dropFollowUp() {
        giveBack()
        rest(for: Self.timeToRead)
    }

    /// Whoever writes does not want to be heard, and what is said in the room meanwhile must not take the field from him.
    func beginWriting() {
        // the answer may still be spoken, and nobody listens on after it then
        wasSpoken = false
        guard isListeningOn else { return }
        fallSilent()
        show(phase, status)
        rest(for: Self.timeToRead)
    }

    /// Everything is said. A job that went on meanwhile is shown again, and otherwise the conversation is over.
    private func rest(for time: Duration) {
        ear.release()
        guard !comeForward() else { return }
        mouth.breatheOut()
        island.end(after: time)
    }

    /// So long an answer stays in the island after its last word.
    private static let timeToRead = Duration.seconds(5)

    /// What the stage shows on the page of this chat. What is under way in another one is none of its business.
    func flight(in chat: ChatSummary.ID) -> Flight {
        guard chat == talkedIn else { return Flight(phase: .idle, altitude: 0, heard: "", status: "", inquiry: nil) }
        return Flight(phase: phase, altitude: altitude, heard: heard, status: status, inquiry: inquiry)
    }

    /// What he should know now, above his chats.
    func notices(at now: Date) -> [Notice] {
        var all: [Notice] = []
        if alone.isOn {
            // no Mac is missed, but its own hands may be
            if !ownWay.isReady { all.append(.warning(localized("Ekrana ulaşamıyorum. Ayarlar'da “Dışarıda”, sonra “Mac olmadan kur” sayfasına bak."))) }
        } else if !isMacThere { all.append(.noMac) } else if !isScreenInReach { all.append(.afar) }
        all += notices.map(Notice.warning)
        let trust = trust.current(at: now)
        return trust.mode == .full ? all + [.fullTrust(end: trust.end)] : all
    }

    /// Asks the owner something that concerns this phone alone. Nil: he did not answer, or wanted something else.
    private func decide(_ inquiry: Inquiry, until: ContinuousClock.Instant) async -> Bool? {
        let request = (Self.orderedFor ?? errand?.id.uuidString ?? own).map(number)
        let at = behind.firstIndex { $0.number == request }
        // one question at a time: a yes must not be for another one
        guard at != nil || phase == .working, deciding == nil, until > .now else { return nil }
        let id = UUID()
        let limit = Task {
            try? await Task.sleep(until: until)
            if !Task.isCancelled, deciding?.id == id { settle(nil) }
        }
        defer { limit.cancel() }
        if let request {
            trails.asked(request, inquiry.question, at: .now)
            chats.asked(request, inquiry)
        }
        return await withCheckedContinuation { continuation in
            guard let at else {
                deciding = (id, request, status, true, continuation)
                return put(inquiry)
            }
            deciding = (id, request, behind[at].status, false, continuation)
            behind[at].inquiry = inquiry
            // he is asked at once if he is at nothing
            if isFree { _ = comeForward() }
        }
    }

    private func settle(_ answer: Bool?) {
        guard let (_, request, before, isBeforeHim, waiting) = deciding else { return }
        deciding = nil
        if answer == nil, let request { chats.replied(request, .none) }
        if !isBeforeHim {
            if let at = behind.firstIndex(where: { $0.number == request }) { behind[at].inquiry = nil }
        } else if phase == .asking { show(.working, before) }
        waiting.resume(returning: answer)
    }

    /// Nothing of this request goes on any more, nor what the phone itself asks him for it.
    private func settle(for request: String) { if deciding?.request == request { settle(nil) } }

    /// From the island or the lock screen, which may still show the question before this one, or one in the same words that another request has asked.
    func answer(_ isGiven: Bool, to question: String, of request: String) {
        // Apple does not say clearly whether iOS asks for his face before a button on the lock screen acts
        guard inquiry?.id == question, asker ?? "" == request, !isGiven || UIApplication.shared.isProtectedDataAvailable else { return }
        answer(isGiven)
    }

    /// Whose question stands before him. Nil if it belongs to no request.
    private var asker: String? { isDecidingBeforeHim ? deciding?.request : (askedBy ?? (job?.need == inquiry ? job?.id : nil)).map(number) }

    /// The request for which the question at hand was asked, if it was one.
    @ObservationIgnored private var askedBy: String?
    /// The agent in this app has asked it. A question of the Mac may belong to no request, and then nobody here has one either.
    private var isAskedHere: Bool { askedBy.map(here.isAt) ?? false }

    /// The question of the Mac to which he said yes last. The yes can come too late there.
    @ObservationIgnored private var agreedTo: String?

    /// He was asked, and the time for an answer is over.
    static let unanswered = localized("Onayını bekledim, gelmeyince bu adımı yapmadım. İstersen yeniden söyle.")

    /// The owner's yes or no to what was asked.
    func answer(_ isGiven: Bool) {
        guard phase == .asking else { return }
        // to the vault only his face says yes, and that is heard of later
        if !isGiven || inquiry?.vault == nil { heardReply(isGiven) }
        reply(isGiven)
    }

    /// The key that he has pressed on the card of this chat. It answers this question of this request and no other.
    func answer(_ isGiven: Bool, in chat: ChatSummary.ID) {
        guard let request = chats.request(in: chat), let question = chats.book(of: chat).question else { return }
        if isBeforeHim(question, of: request) { return answer(isGiven) }
        guard let at = behind.firstIndex(where: { $0.number == request }) else { return resume(request, question, isGiven, nil) }
        // the time for an answer is over, and nobody waits for it
        guard behind[at].inquiry == question else { return chats.replied(request, .none) }
        // to the vault only his face says yes, and he is asked for that where the question is before him
        if isGiven, question.vault != nil {
            let run = behind.remove(at: at)
            stepBack()
            bring(run)
            return answer(isGiven)
        }
        trails.replied(request, isGiven: isGiven, at: .now)
        chats.replied(request, isGiven ? .yes : .no)
        if deciding?.request == request { return settle(isGiven) }
        behind[at].inquiry = nil
        send(.consent(isGiven, to: question.id, of: request, words: nil), about: request)
    }

    private func isBeforeHim(_ question: Inquiry, of request: String) -> Bool { phase == .asking && inquiry == question && asker == request }

    private func heardReply(_ isGiven: Bool) {
        guard let request = asker else { return }
        trails.replied(request, isGiven: isGiven, at: .now)
        chats.replied(request, isGiven ? .yes : .no)
    }

    /// He has said something else instead of yes or no. It agrees to nothing, and whoever asked goes on with it.
    private func answer(inWords words: String, in chat: ChatSummary.ID) {
        guard let request = chats.request(in: chat), let question = chats.book(of: chat).question else { return }
        if let isYes = question.isAgreement(words) { return isYes ? chats.needsKey(request) : answer(false, in: chat) }
        if let at = behind.firstIndex(where: { $0.number == request }) {
            guard behind[at].inquiry == question else {
                // nobody waits for an answer any more, but there is still somebody to hear it
                chats.replied(request, .none)
                return add(words, to: request)
            }
            hasAnswered(request, in: words)
            if deciding?.request == request {
                settle(nil)
                return send(.say(request, words), about: request)
            }
            behind[at].inquiry = nil
            return send(.consent(false, to: question.id, of: request, words: words), about: request)
        }
        guard isBeforeHim(question, of: request), askedBy != nil || isDecidingBeforeHim else { return resume(request, question, false, words) }
        // what the phone itself has asked nobody can answer but with yes or no. Without anybody else who could hear them they are a request of their own
        if request == own { return ask(words, with: nil, in: chat) }
        hasAnswered(request, in: words)
        mouth.hush()
        if isDecidingBeforeHim {
            settle(nil)
            return send(.say(request, words), about: request)
        }
        send(.consent(false, to: question.id, of: request, words: words), about: request)
        (agreedTo, inquiry) = (nil, nil)
        show(.working, localized("Anladım, ona göre sürdürüyorum"))
    }

    private func hasAnswered(_ request: String, in words: String) {
        chats.replied(request, .words(words))
        trails.replied(request, isGiven: false, at: .now)
    }

    /// A job rests while it waits for him, perhaps behind something else. In this app nobody listens to his answer then: it begins the next request, which goes on with the job.
    private func resume(_ request: String, _ question: Inquiry, _ isGiven: Bool, _ words: String?) {
        let isInFront = isBeforeHim(question, of: request)
        if isInFront { mouth.hush() }
        if let words { hasAnswered(request, in: words) } else {
            chats.replied(request, isGiven ? .yes : .no)
            trails.replied(request, isGiven: isGiven, at: .now)
        }
        let said = isGiven ? localized("Tamam, devam ediyorum") : words == nil ? localized("Peki, bırakıyorum") : localized("Anladım, ona göre sürdürüyorum")
        guard isInThisApp else {
            // the Mac has the job, and waits
            link.send(.consent(isGiven, to: question.id, of: request, words: words))
            if let at = resting.firstIndex(where: { $0.id == request }) { resting[at].need = nil }
            guard isInFront else { return }
            (agreedTo, inquiry) = (isGiven ? question.id : nil, nil)
            return show(.working, said)
        }
        var answered = job?.id == request ? job : resting.first { $0.id == request }
        guard let errand = Errand(resting: request, said: answered?.request ?? chats.words(of: request) ?? "", .init(about: question.id, is_given: isGiven, words: words)) else { return }
        answered?.need = nil
        resting.removeAll { $0.id == request }
        if !isInFront {
            stepBack()
            turnToOwner()
        }
        ear.release()
        (heard, job) = (errand.text, answered)
        begin(errand, saying: said)
    }

    private func reply(_ isGiven: Bool) {
        guard phase == .asking else { return }
        mouth.hush()
        if isDecidingBeforeHim { return settle(isGiven) }
        // nobody listens to the answer where a job rests
        if askedBy == nil, let job, let inquiry, job.need == inquiry, isRestingHere { return resume(job.id, inquiry, isGiven, nil) }
        if isGiven, let entry = inquiry?.vault { return openVault(entry) }
        pass(isGiven)
    }

    /// What he is asked about the vault, for the page on which he shows his face.
    var vaultRequest: VaultRequest? {
        guard phase == .asking, isAskedHere, let inquiry, inquiry.vault != nil else { return nil }
        return VaultRequest(question: inquiry.question, place: inquiry.place, parts: inquiry.content, request: heard)
    }

    /// To the vault only his face says yes, wherever he has pressed. A Mac has nothing to ask of it.
    private func openVault(_ entry: String) {
        guard let inquiry, let request = askedBy, isAskedHere, !isLocked else { return pass(false) }
        guard !isOpeningVault else { return }
        (isOpeningVault, vaultTrouble) = (true, nil)
        Task {
            defer { isOpeningVault = false }
            do {
                guard try await vault.open(entry, for: request) else { return }
                // nobody may wait for the answer any more
                guard phase == .asking, self.inquiry == inquiry, askedBy == request, isAskedHere else { return vault.close(after: request) }
                heardReply(true)
                pass(true)
            } catch { vaultTrouble = error.localizedDescription }
        }
    }

    private func pass(_ isGiven: Bool) {
        if let inquiry { send(.consent(isGiven, to: inquiry.id, of: asker, words: nil), about: askedBy) }
        // it is answered, and goes on
        if job?.need == inquiry { job?.need = nil }
        agreedTo = isGiven ? inquiry?.id : nil
        inquiry = nil
        show(.working, isGiven ? localized("Tamam, yapıyorum") : localized("Peki, yapmıyorum"))
    }

    /// Shows the jobs that wait for him once more, after iOS has ended the app meanwhile. Not a word is said: he may have opened it for something else.
    private func showWaiting() {
        guard job == nil, resting.isEmpty, behind.isEmpty, !phase.isBusy, errand == nil, isInThisApp else { return }
        resting = here.waiting()
        for job in resting {
            chats.takeUp(job.id, said: job.request)
            if let need = job.need { chats.asked(job.id, need) }
        }
        guard let last = resting.last, let need = last.need else { return }
        (job, heard, askedBy, inquiry) = (resting.removeLast(), last.request, nil, need)
        talkedIn = chats.chat(of: last.id) ?? talkedIn
        show(.asking, need.question)
        Mouth.announce(Self.spoken(need, isLocked: isLocked))
    }

    /// Whether the job is one of the agent in this app, and stands still until he answers.
    private var isRestingHere: Bool { isInThisApp && job.map { $0.need != nil && place(of: $0.id) == nil } ?? false }

    /// A Mac opens the app at a link to introduce itself, but so can every page and every other app: the owner decides.
    func meet(_ key: Key) {
        if !link.isPaired(with: key) { newcomer = key }
    }

    /// The same after this app was deleted and put here again.
    func call(macAt address: String, proof: String) {
        link.believe(address, proof)
        link.open()
    }

    func decide(onNewcomer isWelcome: Bool) {
        let key = newcomer
        newcomer = nil
        guard isWelcome, let key else { return }
        Task {
            do {
                guard try await OwnerFace.isHere(why: localized("Bu Mac'in iPhone'unu yönetmesine izin vermek için")) else { return newcomer = key }
                if !link.replace(with: key) {
                    status = localized("Mac eşleştirmesi kaydedilemedi.")
                    newcomer = key
                }
            } catch {
                link.send(.note("a new Mac was not let in: \(error)"))
                // the Mac does not ask again by itself
                newcomer = key
            }
        }
    }

    func stop() {
        dismissGuest()
        fallSilent()
        if let request = errand?.id.uuidString { trails.drop(number(of: request)) }
        // a job that waits for him would go on some day when he says "devam"
        let givenUp = isRestingHere ? shownJob.flatMap { giveUp($0.id) } : nil
        for request in [errand?.id.uuidString, own, shownJob?.id] { if let request { chats.ended(number(of: request), givenUp ?? Self.halted, hasWorked: false) } }
        own = nil
        hands.people.hear([])
        Task { await ear.finish() }
        // he only takes back what he was saying
        if phase == .listening, comeForward() { return }
        if givenUp == nil, phase == .working || phase == .asking, let id = shownJob?.id ?? errand?.id.uuidString {
            // no Mac has to hear of what this phone does alone
            if place(of: id) == nil { stopped = (stopped + [id]).suffix(Self.mostStopped) }
            send(.stop(id), about: id)
        }
        if shownJob != nil { job = nil }
        errand = nil
        waiting?.cancel()
        // what has waited for its end
        beginWaiting()
        if comeForward() { return }
        mouth.breatheOut()
        show(.idle, "")
        island.end(after: .zero)
    }

    func follow(_ words: AsyncThrowingStream<String, any Error>, for patience: Duration) {
        hearing = Task {
            guard !Task.isCancelled, let listening = hearing else { return }
            var lastNews = ContinuousClock.now
            var hasEnded = false
            var isSentenceOver = false
            isClear = false
            pauses = []
            (voiceStretches, voiceSince, lastWordAt) = ([], nil, nil)
            var lastVoice = ear.lastVoice
            // listening on after an answer is the one place a voice again can be heard; a new call is the call itself
            let listeningOn = isListeningOn
            let reading = Task {
                do {
                    var last = ""
                    for try await text in words where text != last {
                        // A correction may already be queued when he stops and calls again, before the next poll cancels this reader.
                        guard !listening.isCancelled, !Task.isCancelled else { return }
                        (last, lastNews, lastWordAt) = (text, .now, .now)
                        if isListeningOn { takeUp() }
                        hear(text)
                    }
                } catch {
                    guard !listening.isCancelled, !Task.isCancelled else { return }
                    // the answer that stands there has nothing to do with it
                    if isListeningOn { link.send(.note("cannot listen on: \(error)")) } else { status = localized("Sözlerini alamadım, yarıda kaldı. Bir daha söyler misin?") }
                    // half a sentence may ask for something else than the whole one
                    if !isListeningOn, !isSentenceOver { heard = "" }
                }
                hasEnded = true
            }
            var lastLook = ContinuousClock.now
            var (isDisturbed, isDeaf) = (false, false)
            var asked: [ContinuousClock.Instant] = []
            while !hasEnded, !Task.isCancelled, !isOver(since: lastNews, patience: patience) {
                if isListeningOn, .now - lastLook > Self.betweenLooks {
                    lastLook = .now
                    // a video would stay quiet under the open microphone, and whoever has locked the phone is gone
                    isDisturbed = !followUp.mayStay
                    if isDisturbed { break }
                    // headphones that were just put in end the microphone without a word
                    isDeaf = ear.isDeaf
                    if isDeaf { break }
                }
                // he went on after a pause: the words lag the voice by some 0.2 s, so what stands
                // written now is what stood at the pause, settled; his new words are not written yet
                if ear.lastVoice > lastVoice {
                    let pause = ear.lastVoice - lastVoice
                    if pause > .milliseconds(400), !heard.isEmpty, !isListeningOn { pauses.append((closing, Int(pause / .milliseconds(1)))) }
                    // the first voice heard while listening on, if it is soon after the hand-over, goes into its line
                    if listeningOn, ear.level > Ear.voice { heardAgain(at: ear.lastVoice) }
                    lastVoice = ear.lastVoice
                }
                if ear.level > Ear.voice {
                    if voiceSince == nil { voiceSince = .now }
                } else if let since = voiceSince {
                    voiceStretches.append((from: since, to: .now))
                    voiceSince = nil
                } else if let said = voiceStretches.last, asked.last != said.to, case let now = ContinuousClock.now,
                    LateWord.isMissing(from: now - said.from, to: now - said.to, lastWord: lastWordAt.map { now - $0 }, asked: asked.count) {
                    asked.append(said.to)
                    Task {
                        await ear.askForWords()
                        link.send(.note("asked for a word that is late"))
                    }
                }
                try? await Task.sleep(for: .milliseconds(20))
            }
            if Task.isCancelled { return reading.cancel() }
            isSentenceOver = true
            if isDeaf {
                reading.cancel()
                // or it would close the next one
                await ear.hangUp()
            } else if isListeningOn || heard.isEmpty {
                reading.cancel()
                Task { await ear.finish() }
            } else if isClear {
                // every word is understood; how the recognizer would still polish them does not matter
                reading.cancel()
                Task { await ear.pause() }
            } else {
                await ear.pause()
                await reading.value
            }
            guard !Task.isCancelled else { return }
            // he said nothing more, or thanked: the answer stays where it is
            if isListeningOn {
                isListeningOn = false
                let why = isDeaf ? "the microphone gives nothing" : isDisturbed ? "something else plays, or the phone is locked" : "nobody spoke"
                link.send(.note("listens on no longer after \(Int((.now - answeredAt) / .seconds(1))) s: \(why)"))
                // the island says no longer that it listens
                show(phase, status)
                return isDeaf ? listenFurther(after: "") : rest(for: Self.timeToRead)
            }
            if followUps > 0, (Language.now == .turkish ? FollowUp.isFarewell(heard) : EnglishWords.isFarewell(heard)) {
                link.send(.note("listens on no longer: he said that this was all"))
                giveBack()
                return rest(for: Self.timeToRead)
            }
            handOver()
        }
    }

    /// Asking iOS whether something else plays takes a moment, and nobody waits for the answer.
    private static let betweenLooks = Duration.milliseconds(500)

    private static let longestWithoutCall = Duration.seconds(60)

    /// Whether the owner has said what he wanted to say.
    private func isOver(since lastNews: ContinuousClock.Instant, patience: Duration) -> Bool {
        let now = ContinuousClock.now
        // a television goes on and on. Whoever thinks says what that was
        if let followUpBegan, now - followUpBegan > Self.longestWithoutCall { return true }
        return Ending(isEmpty: isListeningOn || heard.isEmpty, isClear: isClear, sinceWord: now - lastNews, sinceVoice: now - ear.lastVoice, isQuiet: ear.level < Ear.voice, patience: patience).isOver
    }

    private func sayThatHeMaySpeak() {
        link.send(.listening)
        here.stopRecount()
        here.listens(mode: trust.current(at: .now).mode)
    }

    /// Nobody has to think about it. He may have said more since.
    private func isUnderstood(_ text: String) {
        if phase == .listening, text == heard { isClear = true }
    }

    /// Whether the phone does this at once also without a call: nothing of the owner's is told, or what was done a moment ago is taken back, and he hears that.
    private func needsNoJudge(_ order: Order) -> Bool { followUps == 0 || order.needsNoCall || order == .undo && hands.hasJustDone }

    private var hearingForMac: ToMac { .hearing(heard, byPhrase: byPhrase, isCalled: followUps == 0) }

    /// Everything that happens with every new word.
    fileprivate func hear(_ text: String) {
        // the last words of a sentence can come after its end, and would bring its island back
        guard phase == .listening else { return }
        heard = text
        closing = Closing.of(text)
        #if DEBUG
        if ear.rehearsal != nil { link.send(.note("heard \(text)")) }
        #endif
        let order = order(for: text).flatMap { hands.can($0) ? $0 : nil }
        isClear = order.map(Self.endsEarly) ?? false
        // what the phone does by itself nobody need think about. Without a call it may not be meant for us: then somebody thinks ahead, but nothing opens
        // before all of it is said
        if order.map({ !needsNoJudge($0) }) ?? true {
            mayRepeatHearing = !alone.isOn
            link.send(hearingForMac)
            if followUps == 0 { here.hears(text, mode: trust.current(at: .now).mode) }
        }
        island.show(IslandState(phase: .listening, text: text, altitude: altitude, inquiry: nil, outfit: Wardrobe.outfit, doing: nil))
    }

    /// A voice was heard while listening on after the answer. Soon after the hand-over it may be the same thought.
    private func heardAgain(at voice: ContinuousClock.Instant) {
        guard let held = pausesLine else { return }
        let again = HandOver(voice: [], lastWord: nil, nextVoice: Int((voice - held.handedAt) / .milliseconds(1))).again
        sendPausesLine(again: again)
    }

    private func sendPausesLine(again: Int?) {
        guard let held = pausesLine else { return }
        pausesLine = nil
        link.send(.note(held.line + (again.map { " again=\($0)" } ?? "")))
    }

    fileprivate func handOver() {
        // A local order can keep the listening screen up until it finishes.
        mayRepeatHearing = false
        tellTimes()
        if wasSpoken { link.send(.note(ear.loudnessNote)) }
        // counted for a week before any pause is shortened: numbers and classes, never a word of his. The line waits
        // while a voice again could still be heard listening on after the answer; nothing listens longer for it
        if !heard.isEmpty, wasSpoken {
            sendPausesLine(again: nil)
            let now = ContinuousClock.now
            let counted = [Closing.closed, .open, .unknown].compactMap { kind -> String? in
                let mine = pauses.filter { $0.0 == kind }
                return mine.isEmpty ? nil : "\(kind.rawValue)=\(mine.count)/\(mine.reduce(0) { $0 + $1.1 })"
            }
            let stretches = voiceStretches + (voiceSince.map { [(from: $0, to: now)] } ?? [])
            let numbers = HandOver(
                voice: stretches.map { (from: Int(($0.from - now) / .milliseconds(1)), to: Int(($0.to - now) / .milliseconds(1))) },
                lastWord: lastWordAt.map { Int(($0 - now) / .milliseconds(1)) }, nextVoice: nil
            )
            let trail = numbers.trail.map { " trail=\($0)" } ?? ""
            pausesLine = ("pauses \(counted.joined(separator: " "))\(counted.isEmpty ? "" : " ")end=\(closing.rawValue) clear=\(isClear) quiet=\(Int((now - ear.lastVoice) / .milliseconds(1))) voiced=\(numbers.voiced)\(trail)", now)
            Task {
                try? await Task.sleep(for: .seconds(3))
                if pausesLine?.handedAt == now { sendPausesLine(again: nil) }
            }
        }
        lastTurn = .now
        guard !heard.isEmpty else {
            ear.release()
            // unless he has asked for something else since
            if let last = left.last, chats.all.first?.request == last.id.uuidString {
                left.removeLast()
                return waitAgain(for: last)
            }
            if comeForward() { return }
            mouth.breatheOut()
            link.send(.note("heard nothing\(byPhrase ? " after the phrase" : ""): \(ear.hearing.note)\(ear.loss.map { " first lost: \($0)" } ?? "")"))
            // iOS may have taken other talk for his call, and then he does not want to hear of it
            if byPhrase { return leaveAlone() }
            Nudge.failed()
            show(.failed, status.isEmpty ? localized("Bir şey duymadım. Bir daha söyler misin?") : status)
            Mouth.announce(status)
            return island.end(after: Self.timeToRead)
        }
        steps = 0
        followUpBegan = nil
        if isAboutLeft() || goesIntoWork() { return }
        // nobody has to think about "never mind". As long as there is a job it is meant for that, and the agent hears it
        if Language.now == .english, job == nil, EnglishWords.meaning(of: heard) == .drop {
            phase = .working
            return finish(.landed, localized("Tamam, bıraktım."))
        }
        hands.people.hear(ear.readings.first == heard ? ear.readings : [heard])
        let order = order(for: heard)
        let needsNoJudge = order.map(needsNoJudge) ?? false
        hands.beginRequest()
        // whoever speaks to a locked phone may be somebody else
        if isLocked, !trust.lets(order) {
            if followUps > 0 { return dropFollowUp() }
            phase = .working
            return finish(.failed, localized("Telefon kilitli. Kilidini açıp yeniden söyle."))
        }
        // what may have been said to somebody else is judged first, unless nothing comes of it
        guard let order, needsNoJudge else { return passOn() }
        guard hands.can(order) else { return passOn(order, nil) }
        here.forget()
        let request = UUID().uuidString, words = heard, chat = talkedIn
        own = request
        chats.begin(request, said: words, pictures: [], in: chat, at: .now)
        // it asks before it deletes, and only what is being worked on can ask
        if case .forgetPlace = order { show(.working, heard) }
        hearing = Task {
            let clock = ContinuousClock()
            let start = clock.now
            // whatever he wants meanwhile, it comes to its end: nobody could say otherwise whether it was done
            switch await Task(operation: { try await hands.carryOut(order, for: .owner) }).result {
            case let .success(result):
                let done = ToMac.ByItself(words: words, answer: result, at: .now, hasChanged: !order.changesNothing)
                if Task.isCancelled { ended(request, result, hasWorked: true) } else {
                    phase = .working
                    finish(.landed, result)
                }
                if link.isConnected { link.send(.answered(done)) } else { unheard = (unheard + [done]).suffix(Self.mostUnheard) }
                link.send(.note("done by itself in \((clock.now - start) / .milliseconds(1)) ms"))
            case let .failure(error):
                // what is not allowed or does not work here can still be done on the screen
                link.send(.note("not done by itself: \(error)"))
                if Task.isCancelled { putInLine(words, begunAs: request, in: chat) } else { passOn(order, error as? Hands.Failure) }
            }
        }
    }

    /// The phone could not do it by itself, and he is at something else by now. Nothing if he has stopped it.
    private func putInLine(_ words: String, begunAs request: String, in chat: ChatSummary.ID) {
        guard chats.isUnderWay(request) else { return }
        var errand = Errand(text: words, isCalled: true, byPhrase: false)
        (errand.chat, errand.before) = (chat, chats.before(in: chat))
        chats.become(request, errand.id.uuidString)
        chats.wait(errand.id.uuidString)
        line.append(InLine(errand: errand, wasSpoken: false, job: nil))
        if isFree { _ = comeForward() }
    }

    /// The phone could not do it by itself.
    private func passOn(_ order: Order, _ why: Hands.Failure?) {
        guard case .weather = order, isByItself, !(alone.isOn && canWork && mind.canThink) else { return passOn() }
        phase = .working
        finish(.failed, Gone.weather(why))
    }

    /// Has the Mac do it.
    private func passOn() {
        waiting?.cancel()
        begin(Errand(text: heard, isCalled: followUps == 0, byPhrase: byPhrase), saying: heard)
    }

    private func begin(_ errand: Errand, saying status: String) {
        var errand = errand
        // an answer to the card of a job is no request of its own
        if errand.answer == nil {
            let id = errand.id.uuidString
            // whoever speaks to a locked phone may be somebody else
            (errand.chat, errand.before) = (talkedIn, isLocked ? [] : chats.before(in: talkedIn))
            trails.begin(id, said: errand.text, at: wasSpoken ? lastWordAt ?? .now : .now)
            // the phone may have tried it by itself
            if let own { chats.become(own, id) } else { chats.begin(id, said: errand.text, pictures: errand.attachment?.pictures ?? [], in: talkedIn, at: .now) }
            own = nil
        }
        // what he has asked for before goes first
        guard line.count + behind.count + jobsOfMac < atOnce else { return wait(for: errand) }
        start(errand, saying: status)
    }

    /// Others are done first. He reads it in the chat, and hears it if he has spoken.
    private func wait(for errand: Errand) {
        line.append(InLine(errand: errand, wasSpoken: wasSpoken, job: errand.answer == nil ? nil : takeJob()))
        chats.wait(number(of: errand.id.uuidString))
        let isTold = wasSpoken
        if atOnce > 1 { beginWaiting() }
        guard comeForward() else { return show(.idle, "") }
        if isTold { Task { await mouth.say(localized("Sıraya aldım.")) } }
    }

    private func start(_ errand: Errand, saying status: String) {
        (self.errand, wasSent, wasTaken, lostAt) = (errand, false, false, nil)
        // his answer to a card is about what he said then
        hands.people.goesOn(as: errand.id.uuidString, after: errand.answer == nil ? nil : errand.text)
        narration.begin()
        mouth.holdBreath()
        show(.working, status)
        if isInThisApp { waiting = doHere(errand) }
        else if link.isConnected { hand(errand) }
        else { waitForMac() }
        // one that nobody had yet may have made room for this
        if atOnce > 1 { beginWaiting() }
    }

    // MARK: several requests

    /// He wants to say or write something else, and what is at hand goes on behind it.
    private func stepBack() {
        guard phase == .working || phase == .asking else { return }
        // what only this phone has asked is over
        if errand == nil, isDecidingBeforeHim, let own { chats.ended(own, Self.halted, hasWorked: false) }
        defer { self.errand = nil }
        guard let errand else {
            endDecision()
            return layAside()
        }
        // a job of a Mac that does one after the other goes on by itself
        guard shownJob == nil || isInThisApp || isToldApart, !leaveWithMac() else { return endDecision() }
        let id = errand.id.uuidString, job = (isInThisApp || isToldApart) && isJob(id) ? takeJob() : nil
        // where a job waits for him nobody is at the request any more
        if isToldApart, let job, job.need != nil {
            waiting = nil
            return resting.append(job)
        }
        // no Mac has it yet, so it is begun anew afterwards
        if !wasSent, !isInThisApp, !here.isAt(id) {
            waiting?.cancel()
            line.insert(InLine(errand: errand, wasSpoken: wasSpoken, job: job), at: 0)
            chats.wait(job?.id ?? id)
        } else {
            let run = RequestBehind(errand: errand, status: status, doing: doing, steps: steps, inquiry: inquiry, job: job, wasSent: wasSent, wasTaken: wasTaken, wasSpoken: wasSpoken)
            behind.append(run)
            // in this app it may just be begun, and that goes on whatever he wants next
            waiting = nil
            // what the phone asks for it goes with it
            if isDecidingBeforeHim { if deciding?.request == run.number { deciding?.isBeforeHim = false } else { settle(nil) } }
        }
    }

    /// Something else takes the place of what the phone itself asks him now.
    private func endDecision() { if isDecidingBeforeHim { settle(nil) } }

    /// The job goes where its request goes.
    private func takeJob() -> Job? {
        defer { (job, goesOn) = (nil, nil) }
        return job
    }

    /// A job that belongs to no request makes room. He is asked again when nothing else is before him.
    private func layAside() { if isRestingHere || isToldApart, let job = takeJob() { resting.append(job) } }

    /// He wants nothing else any more, so what went on behind it is shown again, before the others what asks him something. False if there is none.
    private func comeForward() -> Bool {
        guard errand == nil else { return false }
        if let at = behind.firstIndex(where: { $0.inquiry != nil }) {
            bring(behind.remove(at: at))
            return true
        }
        if isInThisApp || resting.contains(where: { $0.need != nil }), returnToJob() { return true }
        if let last = behind.popLast() {
            bring(last)
            return true
        }
        return beginNext() || returnToJob()
    }

    private func bring(_ run: RequestBehind) {
        layAside()
        if let job = run.job { (self.job, goesOn) = (job, run.id) }
        (errand, wasSent, wasTaken, steps, doing, wasSpoken, heard) = (run.errand, run.wasSent, run.wasTaken, run.steps, run.doing, run.wasSpoken, run.job?.request ?? run.errand.text)
        talkedIn = run.errand.chat ?? talkedIn
        ear.release()
        mouth.holdBreath()
        show(.working, run.status)
        guard let inquiry = run.inquiry else { return }
        if deciding?.request == run.number {
            askedBy = nil
            deciding?.isBeforeHim = true
            return put(inquiry)
        }
        askedBy = run.id
        inquire(inquiry)
    }

    /// What is before him is a job of the Mac that waits for him, and takes no place there.
    private var isWaitingForHim: Bool { isToldApart && job?.need != nil && isJob(errand?.id.uuidString) }

    /// Whether one more may begin.
    private var hasRoom: Bool { behind.count + (errand == nil || isWaitingForHim ? 0 : 1) + jobsOfMac < atOnce }

    /// He says nothing, hears nothing and waits for nothing that stands before him.
    private var isFree: Bool { !phase.isBusy && telling == nil && reading == nil && !isListeningOn }

    /// The next in the line, if there is room for one. False if not.
    private func beginNext() -> Bool {
        guard errand == nil || isWaitingForHim, hasRoom, !line.isEmpty else { return false }
        let next = line.removeFirst()
        layAside()
        if let job = next.job { self.job = job }
        (wasSpoken, heard, steps, followUps) = (next.wasSpoken, next.errand.text, 0, 0)
        talkedIn = next.errand.chat ?? talkedIn
        hands.people.hear([next.errand.text])
        hands.beginRequest()
        start(next.errand, saying: next.errand.text)
        return true
    }

    /// What waits in the line begins as soon as there is room, also behind something else.
    private func beginWaiting() {
        let isHere = isInThisApp
        guard isHere || atOnce > 1 && link.isConnected else {
            // the Mac does it while the job waits for him, perhaps for hours. He is asked again after it
            if let job, job.need != nil, !isBusy(besides: job) { _ = beginNext() }
            return
        }
        while hasRoom, !line.isEmpty {
            let next = line.removeFirst()
            if !isHere, let why = give(next.errand) {
                ended(next.number, why, hasWorked: false)
                continue
            }
            behind.append(RequestBehind(errand: next.errand, status: next.errand.text, doing: nil, steps: 0, inquiry: nil, job: next.job, wasSent: !isHere, wasTaken: false, wasSpoken: next.wasSpoken))
            hands.people.goesOn(as: next.id, after: next.errand.text)
            if isHere { _ = doHere(next.errand) }
        }
    }

    /// Whether it is still to be done, before him or behind something else.
    private func isWanted(_ errand: Errand) -> Bool { self.errand == errand || behind.contains { $0.errand == errand } }

    /// The same of a request or job with this number.
    private func isUnderWay(_ request: String) -> Bool { [errand?.id.uuidString, guest?.id].contains(request) || isJob(request) || behind.contains { $0.id == request || $0.number == request } || resting.contains { $0.id == request } }

    /// What he says to a chat in which something is under way goes into that, and begins nothing of its own.
    private func goesIntoWork() -> Bool {
        // a plain yes or no is for whoever asks, also behind what he is at. Anything else he may say about whatever he wants: nobody has read him that question yet
        if wasSpoken, !isChosenByKey, chats.book(of: talkedIn).question == nil, let asking = behind.first(where: { $0.inquiry?.isAnswered(by: heard) == true }) { talkedIn = asking.errand.chat ?? talkedIn }
        guard wasSpoken, let request = chats.request(in: talkedIn) else { return false }
        // he has not chosen this chat, and what the phone does by itself is about nothing else
        if talkedIn != chosenChat, let order = order(for: heard), needsNoJudge(order) {
            talkedIn = UUID()
            return false
        }
        let words = heard
        // a job that waits for him takes its place again, and hears him there
        if let at = resting.firstIndex(where: { $0.id == request }) { job = resting.remove(at: at) }
        if let job, job.id == request {
            phase = .idle
            look(at: job)
        }
        write(words, with: nil, in: talkedIn)
        if phase == .listening {
            phase = .working
            if !comeForward() { show(.idle, "") }
        }
        if chats.book(of: talkedIn).needsKey { Task { await mouth.say(localized("Bunun için karttaki tuşa basman gerekiyor.")) } }
        return true
    }

    /// News of a request that goes on behind something else.
    private func take(_ message: FromMac, behind at: Int) {
        let run = behind[at]
        switch message.type {
        case .working: behind[at].hear(message)
        case .expired:
            if let asked = run.inquiry, asked.id == message.about { chats.replied(run.number, .none) }
            behind[at].hear(message)
        case .ask:
            guard let asked = message.inquiry else { return }
            trails.asked(run.number, asked.question, at: .now)
            // whoever holds a locked phone neither reads nor hears what its owner is asked
            if isLocked, here.isAt(run.id) { return send(.consent(false, to: asked.id, of: run.number, words: nil), about: run.number) }
            chats.asked(run.number, asked)
            behind[at].hear(message)
            // he is asked at once if he is at nothing
            if isFree { _ = comeForward() }
        case .order: if let id = message.id { carryOut(message.order, id: id, for: message.task) }
        case .job where isToldApart && message.job?.need != nil:
            // from now on it waits in the book of the Mac, and his answer goes on with it
            guard let job = message.job else { return }
            drop { $0.id == run.id }
            keep(job)
        case .job where here.isAt(run.id) || isToldApart:
            guard let job = message.job else { return }
            become(run.id, job.id)
            if deciding?.request == run.number { deciding?.request = job.id }
            behind[at].job = job
            write(down: job)
        // one of the Mac goes on by itself, as ever
        case .job:
            drop { $0.id == run.id }
            look(at: message.job)
            beginWaiting()
        case .rests:
            drop { $0.id == run.id }
            if let job = run.job { resting.append(job) }
            beginWaiting()
            if isFree { _ = comeForward() }
        case .done, .answer, .failed:
            drop { $0.id == run.id }
            ended(run.number, message.text ?? "", hasWorked: message.type != .failed)
            sayAside(run, message.text ?? "")
            beginWaiting()
            if isFree { _ = comeForward() }
        default: break
        }
    }

    /// A job of the Mac that is neither before him nor behind what is.
    private func keep(_ news: Job) {
        // it was on its way when he stopped it
        guard !stopped.contains(news.id) else { return link.send(.stop(news.id)) }
        write(down: news)
        if let at = resting.firstIndex(where: { $0.id == news.id }) { resting[at] = news } else { resting.append(news) }
        // he is asked at once if he is at nothing
        if news.need != nil, isFree { _ = comeForward() }
        // one that waits for him takes no place
        beginWaiting()
    }

    /// News of one of these. Its steps stand in its chat already.
    private func take(_ message: FromMac, resting at: Int) {
        switch message.type {
        case .job: if let news = message.job { keep(news) }
        // in the middle of a part. His answer goes the same way as one to what a part needs
        case .ask:
            guard let asked = message.inquiry else { return }
            var asking = resting[at]
            asking.need = asked
            trails.asked(asking.id, asked.question, at: .now)
            keep(asking)
        case .expired:
            guard resting[at].need != nil, resting[at].need?.id == message.about else { return }
            chats.replied(resting[at].id, .none)
            resting[at].need = nil
        case .order: if let id = message.id { carryOut(message.order, id: id, for: message.task) }
        case .done, .answer, .failed:
            ended(resting.remove(at: at).id, message.text ?? "", hasWorked: message.type != .failed)
            beginWaiting()
            if isFree { _ = comeForward() }
        default: break
        }
    }

    /// Nothing of these goes on behind anything any more.
    private func drop(behind isGone: (RequestBehind) -> Bool) {
        for run in behind where isGone(run) { settle(for: run.number) }
        behind.removeAll(where: isGone)
    }

    /// He has asked for it aloud and may look at nothing, so he hears how it ended although something else is before him.
    private func sayAside(_ run: RequestBehind, _ text: String) {
        guard run.wasSpoken, !isLocked, !text.isEmpty else { return }
        let title = chats.chat(of: run.number).flatMap(chats.row)?.title
        Task {
            var isTaken: Bool { mouth.isSaying || telling != nil || phase == .listening || isListeningOn }
            // nobody is interrupted for it, and after a while it is no news any more
            for _ in 0..<150 where isTaken { try? await Task.sleep(for: .milliseconds(200)) }
            // he may have put the phone down meanwhile
            guard !isTaken, !isLocked else { return }
            await mouth.say([title, Self.aloud(Markdown(text))].compactMap(\.self).joined(separator: ": "))
        }
    }

    /// What came of a request, in its chat and for its picture.
    private func ended(_ request: String, _ text: String, hasWorked: Bool) {
        // what he said too late for it is asked for now, below its answer
        if let chat = chats.chat(of: request), let late = chats.takeBack(request) { Task { ask(late, with: nil, in: chat) } }
        // a page that moved is its own answer
        chats.ended(request, text.isEmpty ? localized("Tamam") : text, hasWorked: hasWorked)
        trails.end(request, turn: UUID(uuidString: request) ?? UUID(), text, hasWorked: hasWorked, at: .now)
    }

    /// Ends what is under way in this chat, or takes it out of the line.
    func stop(in chat: ChatSummary.ID) {
        guard let request = chats.request(in: chat) else { return }
        if request == errand.map({ number(of: $0.id.uuidString) }) || request == own || request == shownJob?.id { return stop() }
        let place = place(of: request), hasBegun = !line.contains { $0.number == request }
        if let place { here.hear(.stop(place), about: place) } else if !isInThisApp, hasBegun {
            stopped = (stopped + [request]).suffix(Self.mostStopped)
            link.send(.stop(request))
        }
        line.removeAll { $0.number == request }
        drop { $0.number == request }
        resting.removeAll { $0.id == request }
        // where nobody is at a job it waits in the book, and is taken out of that
        chats.ended(request, place == nil ? giveUp(request) ?? Self.halted : Self.halted, hasWorked: false)
        trails.drop(request)
        beginWaiting()
    }

    /// Takes a job of the agent in this app that waits for him out of its book, and comes back with what he is told of it.
    private func giveUp(_ job: String) -> String? { isInThisApp ? here.giveUp(job) : nil }

    /// Whoever thinks for the agent in this app is gone.
    private func stopHere() {
        for run in behind where here.isAt(run.id) { if let chat = chats.chat(of: run.number) { stop(in: chat) } }
        if let errand, here.isAt(errand.id.uuidString) { stop() }
    }

    private static let halted = localized("Durdurdun.")

    /// Longer than anything the hands do (`OwnWay.patience`).
    private static let timeToEnd = Duration.seconds(30)

    /// Without any Mac. What the phone cannot do alone yet is told as before.
    private func doHere(_ errand: Errand) -> Task<Void, Never> {
        let mode = trust.current(at: .now).mode
        return Task {
            // one that he has just stopped comes to its end first: the hands may still be at something
            let start = ContinuousClock.now
            while !here.hasRoom || (alone.isOn && link.isConnected), !Task.isCancelled, ContinuousClock.now - start < Self.timeToEnd {
                try? await Task.sleep(for: .milliseconds(50))
                if ContinuousClock.now - start > .seconds(1), self.errand == errand, status == errand.text {
                    show(.working, localized("Öncekini bitiriyorum"))
                    narrate(status)
                }
            }
            guard !Task.isCancelled, isWanted(errand) else { return }
            let beginning = await here.begin(errand, mode: mode)
            guard isWanted(errand) else {
                // he has stopped it meanwhile
                if beginning == .begun { here.hear(.stop(errand.id.uuidString), about: errand.id.uuidString) }
                return
            }
            // he is at something else, and hears of it in its chat
            if self.errand != errand, beginning != .begun {
                let number = behind.first { $0.errand == errand }?.number ?? errand.id.uuidString
                drop { $0.errand == errand }
                ended(number, localized("Başlayamadım. Bir daha söyler misin?"), hasWorked: false)
                // its place is free
                return beginWaiting()
            }
            switch beginning {
            case .begun, .takenBack: break
            // nobody can tell any more whether it was meant for us
            case .notAlone, .notReady, .beyondIt:
                guard isByItself, followUps > 0 else { return sayWhyNot(beginning, errand) }
                self.errand = nil
                chats.dropped(errand.id.uuidString)
                dropFollowUp()
            case .busy: finish(.failed, localized("Önceki isteğin hâlâ sürüyor, yenisine başlayamadım. Bitmesini bekleyip yeniden söyle."))
            }
        }
    }

    /// Why a request was not begun here. A Mac may have it if there is one.
    private func sayWhyNot(_ beginning: Here.Beginning, _ errand: Errand) {
        switch beginning {
        case .notAlone where alone.isOn: finish(.failed, Alone.Lack.macStillThere.text)
        // a Mac was paired in this moment. Nothing was done yet, so it may have it
        case .notAlone: if link.isConnected { hand(errand) } else { waitForMac() }
        case .notReady where isLocked: finish(.failed, localized("Telefon kilitli. Kilidini açıp yeniden söyle."))
        case .notReady where alone.isOn: finish(.failed, (ownWay.state.isShutOut && !ownWay.state.hasWay ? Alone.Lack.shutOut : .hands).text)
        case .beyondIt where alone.isOn: finish(.failed, (mind.canThink ? Alone.Lack.beginning : .thought).text)
        case .notReady, .beyondIt: stopWaiting()
        case .begun, .takenBack, .busy: break
        }
    }

    /// To the agent in this app if it has this request, and otherwise to the Mac.
    private func send(_ message: ToMac, about request: String?) {
        if let request, let place = place(of: request) { here.hear(message, about: place) } else { link.send(message) }
    }

    /// Under which number the agent in this app is at this, which may be that of what he has said to go on with a job. Nil if it is not.
    private func place(of request: String) -> String? {
        [request, job?.id == request ? goesOn : nil, behind.first { $0.number == request }?.id].compactMap(\.self).first(where: here.isAt)
    }

    /// Sends it to the Mac. What he hears instead if that cannot be, and then nothing was sent.
    private func give(_ errand: Errand) -> String? {
        if errand.attachment != nil {
            guard takesAttachments == true else { return Self.needsPhone }
            guard ToMac.task(errand).fitsIntoLine else { return Self.tooLarge }
        }
        link.send(.task(errand))
        return nil
    }

    private func hand(_ errand: Errand) {
        watching?.cancel()
        watching = Task {
            while true {
                try? await Task.sleep(for: .seconds(5))
                guard !Task.isCancelled, isWanted(errand) else { return }
                link.seeWhetherItIsThere()
            }
        }
        // the Mac has only just come, and says in a moment whether it takes that (`hears`)
        if errand.attachment != nil, takesAttachments == nil { return }
        if let why = give(errand) { return finish(.failed, why) }
        wasSent = true
    }

    /// The Mac on this line has said what it can do, or has not said it. What has something added has waited for that, also what it had before the line broke: the Mac knows whether it has done it.
    private func hears(takesAttachments: Bool) {
        self.takesAttachments = takesAttachments
        guard !isInThisApp else { return }
        for run in behind where run.wasSent && run.job == nil && run.errand.attachment != nil {
            guard let why = give(run.errand) else { continue }
            drop { $0.id == run.id }
            ended(run.number, why, hasWorked: false)
        }
        if let errand, errand.attachment != nil, !isJob(errand.id.uuidString), !here.isAt(errand.id.uuidString) { hand(errand) }
    }

    /// The request for which he has heard that it goes on once the Mac is back.
    @ObservationIgnored private var promised: String?

    /// Whether this is about the job that the Mac keeps, and goes on with when it is back.
    private var isOfJob: Bool { job != nil && (errand == nil || errand?.id.uuidString == job?.id) }

    /// The Mac has the request, and the line to it is gone. It goes on there when the line is back, so whoever calls meanwhile does not end it: he may
    /// want to say "devam et" as well as "vazgeç". False if there is none.
    private func leaveWithMac() -> Bool {
        guard let errand, wasSent, !link.isConnected else { return false }
        waiting?.cancel()
        leave(errand, Gone.text(isJob: isOfJob, wasSent: true, wasTaken: wasTaken, hasMac: true))
        self.errand = nil
        return true
    }

    /// Nobody knows when the Mac is back, so its chat says that much. What comes of it is told there later.
    private func leave(_ errand: Errand, _ text: String) {
        left = (left + [errand]).suffix(Self.mostLeft)
        chats.ended(errand.id.uuidString, text, hasWorked: false)
    }

    /// The same for what goes on behind something else, once it has waited for the line as long as anything does.
    private func leaveBehind() {
        guard behind.contains(where: \.wasSent) else { return }
        Task {
            try? await Task.sleep(for: Gone.patienceForTheMac)
            guard !link.isConnected else { return }
            for run in behind where run.wasSent { leave(run.errand, Gone.text(isJob: false, wasSent: true, wasTaken: run.wasTaken, hasMac: true)) }
            drop(behind: \.wasSent)
            if isFree { _ = comeForward() }
        }
    }

    /// He said nothing else, so it is waited for as before.
    private func waitAgain(for errand: Errand) {
        chats.takeUp(errand.id.uuidString, said: errand.text)
        (self.errand, wasSent, heard) = (errand, true, errand.text)
        mouth.holdBreath()
        show(.working, localized("Mac'ine bağlanıyorum"))
        if link.isConnected { hand(errand) } else { waitForMac() }
    }

    /// Whether what he said is about the request that was left with the Mac.
    private func isAboutLeft() -> Bool {
        guard let last = left.last else { return false }
        switch Language.now == .turkish ? LeftBehind.meaning(of: heard) : EnglishWords.meaning(of: heard) {
        case .goOn:
            // the Mac takes it up by these words, also after he has had something else done
            if link.isConnected {
                left.removeLast()
                return false
            }
            // it goes on by itself, whatever was done since
            unheard = unheard.map { ToMac.ByItself(words: $0.words, answer: $0.answer, at: $0.at, hasChanged: false) }
            left.removeLast()
            waitAgain(for: last)
        case .drop:
            left.removeLast()
            stopped = (stopped + [last.id.uuidString]).suffix(Self.mostStopped)
            if link.isConnected { link.send(.stop(last.id.uuidString)) }
            let request = UUID().uuidString
            own = request
            chats.begin(request, said: heard, pictures: [], in: talkedIn, at: .now)
            phase = .working
            finish(.landed, localized("Tamam, bıraktım."))
        case .other: return false
        }
        return true
    }

    private func stopWaiting() {
        // what comes of it is told later
        if wasTaken, let errand { left = (left + [errand]).suffix(Self.mostLeft) }
        lostAt = nil
        // without a call, and nobody can tell any more whether it was one. What was begun he hears of
        if followUps > 0, job == nil, !wasTaken {
            if let request = errand?.id.uuidString { chats.dropped(request) }
            errand = nil
            return dropFollowUp()
        }
        finish(.failed, Gone.text(isJob: isOfJob, wasSent: wasSent, wasTaken: wasTaken, hasMac: link.pairing != .missing))
    }

    /// Why the Mac cannot be sent away now. Nil if it can.
    var whyNotAlone: String? {
        if errand != nil || !left.isEmpty || job != nil || !behind.isEmpty || !line.isEmpty || !resting.isEmpty { return localized("Bir iş sürüyor. Bitince açabilirsin.") }
        guard ownWay.isReady else { return localized("Ekrana ulaşamıyorum, “Dışarıda da çalış” ya da telefonun kapısı hazır değil. Ayarlar'da “Dışarıda” sayfasına bak.") }
        guard link.pairing == .missing || link.canCall else { return localized("Mac'ini geri çağırabileceğim bir yol yok. Ayarlar'da “Dışarıda” sayfasına bak.") }
        return mind.canThink ? nil : localized("Önce kendi anahtarını ver, yoksa düşünme isteyen hiçbir işi yapamam.")
    }

    /// Why the Mac cannot be had back now.
    private var whyNotBack: String? {
        // two of them must not press on one screen
        if here.isBusy { return localized("Bir iş yapıyorum, o yüzden şimdi kapatamıyorsun. Bitmesini bekle.") }
        // it stands in the book of the agent in this app, and no Mac can go on with it
        if !resting.isEmpty || isRestingHere { return localized("Bir iş cevabını bekliyor. Önce onu yanıtla ya da durdur.") }
        return !alone.hasMacHeard || link.pairing == .missing || link.canCall ? nil : localized("Mac'ini geri çağırabileceğim bir yol yok. Ayarlar'da “Dışarıda” sayfasına bak.")
    }

    /// How the switch "Mac olmadan çalış" stands.
    var shownAlone: OutsideState.Alone {
        guard alone.isOn else { return whyNotAlone.map { .impossible($0) } ?? .off }
        if let whyNotBack { return .kept(whyNotBack) }
        guard !alone.hasMacHeard else { return alone.missing.map { .incomplete($0) } ?? .on }
        return .beginning(isMacThere ? localized("Mac'in telefondan çıkıyor. Uzun sürerse Mac'teki Freefall eskidir, onu da güncelle.") : localized("Mac'in bunu henüz duymadı. O çıkana kadar isteklerini yapamam; Mac'i açar mısın?"))
    }

    /// Has the phone do everything by itself. The Mac hears it now, or as soon as it comes.
    func leaveMac() {
        guard !alone.isOn, whyNotAlone == nil else { return }
        alone = Alone(isOn: true, hasMacHeard: link.pairing == .missing)
        // what he has stopped, the Mac still has to hear
        (notices, unheard) = ([], [])
        if link.isConnected { link.send(.settings(WireSettings(trust.current(at: .now), worksAlone: true))) } else { link.open() }
    }

    /// The Mac may come in again. It does so when it is called.
    func takeMacBack() {
        guard alone.isOn, whyNotBack == nil else { return }
        alone = .no
        if link.isConnected { link.send(.settings(WireSettings(trust.current(at: .now), worksAlone: false))) } else { link.open() }
    }

    private static let uncertain = localized("Bunun olup olmadığını göremedim. Yeniden istemeden önce olmuş mu, bak.")

    private func pairingChanged() {
        mayRepeatHearing = false
        lookAtPlans()
        // what is being done in this app has nothing to do with a Mac, and no Mac may do it once more
        let hadOldWork = !here.isBusy && (shownJob != nil || !left.isEmpty || (errand != nil && wasSent) || (phase == .asking && !isDecidingBeforeHim))
        // beside a Mac the agent in this app does nothing, so nobody goes on with what waits in its book
        if !isInThisApp {
            for job in resting + [job].compactMap(\.self) where chats.isUnderWay(job.id) { chats.ended(job.id, here.giveUp(job.id) ?? Self.uncertain, hasWorked: false) }
            resting = []
        }
        job = nil
        (stopped, hasToldApart) = ([], false)
        // the new one has not heard it
        if alone.isOn { alone.hasMacHeard = false }
        // another Mac must not do again what the one before may have done
        (left, unheard) = ([], [])
        for run in behind where run.wasSent { chats.ended(run.number, Self.uncertain, hasWorked: false) }
        drop(behind: \.wasSent)
        toldAddress = nil
        doing = nil
        planTimeout?.cancel()
        planBook = PlanBook(saved: nil)
        notices = []
        memory.show([])
        brains.show(nil, [])
        ear.names = []
        lastSeen = LastSeen()
        if hadOldWork {
            waiting?.cancel()
            // The former Mac may have executed the request; do not make a new Mac do it again.
            finish(.failed, Self.uncertain)
        }
        // An errand not yet given to any Mac stays here, as does locally composed text.
    }

    func resumeListening(_ send: (ToMac) -> Void) {
        guard phase == .listening else { return }
        send(.listening)
        if mayRepeatHearing, !heard.allSatisfy(\.isWhitespace) { send(hearingForMac) }
    }

    private func macCame(_ isThere: Bool) {
        // the Mac ends it when its line goes, and a new line knows nothing of it
        if let guest {
            self.guest = nil
            chats.ended(guest.id, Self.halted, hasWorked: false)
            show(.idle, "")
            island.end(after: .zero)
        }
        isMacThere = isThere
        // it says so anew on each line
        (takenByMac, takesAttachments) = (nil, nil)
        if !isThere {
            trails.lostLine(at: .now)
            leaveBehind()
        }
        planTimeout?.cancel()
        planBook.lineChanged()
        if isThere {
            // the screen reader serves one at a time
            if !link.isCall { ownWay.rest() }
            ownWayChanged()
            // before anything else, because the Mac works on the app that is in front
            visitor.macCame()
            // one that is to go has to hear what he stopped, too, or it would go on with that some day
            if alone.isOn { for request in stopped { link.send(.stop(request)) } }
            link.send(.settings(WireSettings(trust.current(at: .now), worksAlone: alone.isOn)))
            // it leaves as soon as it has read this, and everything else is only for one that stays
            if alone.isOn { return }
            if let address = PrivateNetwork.address { link.send(.place(address, port: ownWay.state.port)) }
            tellArrivals()
            // before what he has asked for since, or it would end that
            for request in stopped { link.send(.stop(request)) }
            // what broke off does not go on by itself then: it may be what the phone has done meanwhile, in other words
            for done in unheard { link.send(.answered(done)) }
            unheard = []
            // the Mac knows whether it has done it
            for run in behind where run.wasSent && run.job == nil && run.errand.attachment == nil { link.send(.task(run.errand)) }
            // nothing goes on while he speaks
            resumeListening(link.send)
        }
        // no request waits for one that is not wanted
        if alone.isOn { return }
        job?.need = nil
        if !isInThisApp { for at in resting.indices { resting[at].need = nil } }
        // what the phone does or asks by itself has no need of the Mac, even while a job of the Mac is under way
        guard !here.isBusy, phase == .working || phase == .asking, errand != nil || shownJob != nil else { return }
        waiting?.cancel()
        // the Mac hears a yes only on the line on which it asked; what a job needs it asks again on the next one
        if inquiry != nil, !isDecidingBeforeHim {
            mouth.hush()
            // his own words would stand there as "Başlıyorum", and he has not said yes
            show(.working, localized("Mac'ine bağlanıyorum"))
        }
        guard isThere else { return waitForMac() }
        // iOS may wake the app for the Mac before the end of the wait was noticed
        if !isOfJob, Gone.isTooLate(since: lostAt, at: .now, wasSent: wasSent) { return stopWaiting() }
        lostAt = nil
        // told again if the connection broke; the Mac knows whether it has done it
        if let errand, !(hasToldApart && isJob(errand.id.uuidString)), isScreenInReach || errand.id.uuidString != job?.id { return hand(errand) }
        // the parts of a job need the screen
        if !isScreenInReach { finish(.failed, localized("Ekrana şu an ulaşamıyorum. Ulaşınca kaldığım yerden devam ederim.")) }
    }

    private func waitForMac() {
        let start = lostAt ?? .now
        lostAt = start
        waiting = Task {
            var (isTold, isPromised) = (false, false)
            // a job is with the Mac, however this phone came to wait for it
            while !Gone.isTooLate(since: start, at: .now, wasSent: wasSent || isOfJob) {
                // a bell can get lost, and a Mac that was busy when it rang does not come by itself
                link.open()
                try? await Task.sleep(for: .milliseconds(700))
                guard !Task.isCancelled else { return }
                if !isTold, ContinuousClock.now - start > .seconds(1) {
                    isTold = true
                    show(.working, localized("Mac'ine bağlanıyorum"))
                    narrate(status)
                }
                // only what the Mac is known to have goes on by itself
                if !isPromised, isOfJob || wasTaken, ContinuousClock.now - start > Gone.patience {
                    isPromised = true
                    show(.working, localized("Bağlantı koptu, gelince sürdüreceğim"))
                    let request = errand?.id.uuidString ?? job?.id
                    guard Gone.isNews(request, after: promised) else { continue }
                    promised = request
                    let news = localized("Bağlantı koptu. Gelince sürdüreceğim.")
                    if !siri.tell(.answered(news)) { await mouth.say(news) }
                }
            }
            // whoever ended the wait while that was said speaks next
            guard !Task.isCancelled else { return }
            stopWaiting()
        }
    }

    /// What came of a request that was left with the Mac. True if it is told now like any other; while he speaks or hears something else it only
    /// goes into the list.
    private func takeLate(_ message: FromMac, for task: String) -> Bool {
        guard let at = left.firstIndex(where: { $0.id.uuidString == task }), [.done, .answer, .failed].contains(message.type), let text = message.text, !text.isEmpty else { return false }
        let late = left.remove(at: at)
        chats.toldLate(task, text, hasWorked: message.type != .failed)
        guard errand == nil, isFree else { return false }
        (errand, heard, talkedIn) = (late, late.text, chats.chat(of: task) ?? talkedIn)
        phase = .working
        return true
    }

    /// Whether this is what came of a request that was left with the Mac.
    private func isLate(_ message: FromMac) -> Bool {
        left.contains { $0.id.uuidString == message.task } && [.done, .answer, .failed].contains(message.type)
    }

    /// Ends listening on for something that he should hear now.
    private func tellFirst(_ message: FromMac) {
        isListeningOn = false
        let pairing = link.pairingID
        Task { [hearing] in
            await endListeningOn(hearing)
            guard link.pairingID == pairing else { return }
            take(message)
        }
    }

    private func take(_ message: FromMac) {
        let text = message.text ?? ""
        if message.type == .recounted {
            if let request = message.id { trails.named(request, message.moments ?? []) }
            return
        }
        // also of a request about which nothing else is shown meanwhile
        if let task = message.task {
            let request = number(of: task)
            switch message.type {
            case .working:
                trails.working(request, text, message.doing, at: .now)
                chats.working(request, text, message.doing)
            case .missed: return chats.missed(request)
            case .heard: return chats.heard(request, message.count ?? 1)
            case .helpers: return chats.helpers(request, message.helpers ?? [])
            case .note: return chats.note(request, from: message.from ?? "", to: message.to ?? "", text)
            case .picture: return message.jpeg.map { chats.looked(request, at: $0, name: message.name ?? "") } ?? ()
            case .writing: return chats.writing(request, text)
            default: break
            }
            if let at = behind.firstIndex(where: { $0.id == task }) { return take(message, behind: at) }
            if let at = resting.firstIndex(where: { $0.id == task }) { return take(message, resting: at) }
        }
        if message.type == .visitor { return welcome(message) }
        // nobody has begun to speak, and the loudspeaker needs the microphone closed
        if isListeningOn, message.type == .report || isLate(message) { return tellFirst(message) }
        if let guest, message.task == guest.id, [.done, .answer, .failed].contains(message.type) { return seeOff(guest, message) }
        // late news of something that was stopped
        if let task = message.task, message.type != .job, task != errand?.id.uuidString, !isJob(task), task != guest?.id, !takeLate(message, for: task) { return }
        if message.isWork, message.task != nil, message.task == errand?.id.uuidString { wasTaken = true }
        switch message.type {
        case .hello, .ready, .pong, .bell, .introduction, .leaving, .visitor, .recounts, .recounted, .missed, .heard, .helpers, .note, .picture, .writing: break
        #if DEBUG
        case .rehearse:
            guard let link = message.link.flatMap(URL.init(string:)) else { break }
            // an app that iOS has started behind others has no page yet that takes it, and it stayed mute (2026-12-31)
            let words = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == "words" }?.value
            if let words, ["silent", "aloud"].contains(words) { Loudspeaker.isSilent = words == "silent" } else { onRehearsal(link) }
        #endif
        case .known: isUnderstood(text)
        case .atOnce:
            (takenByMac, hasToldApart) = (max(1, message.count ?? 1), true)
            if !isInThisApp { link.send(.keeps((resting + behind.compactMap(\.job) + [job].compactMap(\.self)).map(\.id))) }
            hears(takesAttachments: message.takesAttachments == true)
            beginWaiting()
        case .plans:
            if takesAttachments == nil { hears(takesAttachments: false) }
            let list = message.plans ?? []
            planBook.receive(list)
            if planBook.change == nil { planTimeout?.cancel() }
            hands.arrivals.watch(list.compactMap(\.watch))
            lastSeen.record(plans: list)
        case .memory:
            memory.show(message.rows ?? [])
            lastSeen.memory = message.rows ?? []
            ear.names = message.names ?? []
            if let forgotten = message.forgotten { forget(forgotten) }
        case .brains:
            brains.show(message.used, message.providers ?? [])
            (lastSeen.brain, lastSeen.brains) = (message.used, message.providers ?? [])
        case .notices: notices = message.notices ?? []
        case .opening:
            // the opening of a long answer, said while the rest of it is written; the answer follows
            guard phase == .working, !text.isEmpty, early?.errand != errand?.id, !siri.isWaiting else { return }
            let opening = Markdown.aloud(text)
            early = (errand?.id, opening, Task { await mouth.say(opening) })
        case .working:
            // that of a job which goes on behind something else stands in its chat
            guard phase == .working, shownJob != nil || !isJob(message.task) else { return }
            // a thought is no step on the way
            if message.doing != .thinking { steps += 1 }
            doing = message.doing
            let shown = guest?.says(text) ?? text
            show(.working, shown)
            // nor is it worth a word, and ten of them would drown the steps
            if message.doing != .thinking { narrate(shown) }
        case .look:
            // iOS waits for his face, and he may have put the phone down
            guard phase == .working || job != nil else { return }
            if phase == .working { show(.working, text) }
            if !siri.tell(.asks(text)) { Task { await mouth.say(text) } }
        case .ask:
            // a Mac from before 2026-12-28 does not say that the last question has expired
            guard phase == .working || phase == .asking, let asked = message.inquiry else { return }
            endDecision()
            // whoever holds a locked phone neither reads nor hears what its owner is asked
            if isLocked, let asker = message.task, here.isAt(asker) { return send(.consent(false, to: asked.id, of: asker, words: nil), about: asker) }
            askedBy = message.task
            if let request = message.task.map(number) {
                trails.asked(request, asked.question, at: .now)
                chats.asked(request, asked)
            }
            inquire(asked)
        case .expired:
            // his yes may have been on its way, and then he has read that it is being done
            guard !isDecidingBeforeHim, let about = message.about, phase == .asking ? inquiry?.id == about : phase == .working && agreedTo == about else { return }
            agreedTo = nil
            if let request = askedBy ?? errand?.id.uuidString { chats.replied(number(of: request), .none) }
            show(.working, Self.unanswered)
            Task { await mouth.say(Self.unanswered) }
        case .order:
            // planned work comes without a request, whatever the app is doing
            guard phase == .working || message.task == nil || isJob(message.task) else { return }
            if let id = message.id { carryOut(message.order, id: id, for: message.task) }
        case .job:
            if let task = message.task, task == errand?.id.uuidString {
                goOn(task, with: message.job)
                // another one that went on by itself does not end for this
                if isToldApart, let job, job.id != message.job?.id { resting.append(job) }
            } else if isToldApart, let news = message.job, !isJob(news.id), errand != nil || job != nil { return keep(news) }
            look(at: message.job)
            if isWaitingForHim { beginWaiting() }
        case .rests:
            // it stands in the book now, with the card that he sees, and he may want anything else meanwhile, or nothing for hours
            ear.release()
            errand = nil
            waiting?.cancel()
            if shownJob == nil, !phase.isBusy || phase == .working { _ = returnToJob() }
            beginWaiting()
        // whoever thinks takes it for something that was not said to him
        case .failed where text.isEmpty && followUps > 0 && phase == .working && job == nil:
            if let request = errand?.id.uuidString {
                trails.drop(request)
                chats.dropped(request)
            }
            errand = nil
            waiting?.cancel()
            inVain += 1
            let said = heard
            giveBack()
            listenFurther(after: said)
        case .failed where text.isEmpty && byPhrase && phase == .working && job == nil:
            if let request = errand?.id.uuidString {
                trails.drop(request)
                chats.dropped(request)
            }
            errand = nil
            waiting?.cancel()
            leaveAlone()
        case .done, .answer, .failed:
            let result: Phase = message.type == .failed ? .failed : .landed
            if let job, isJob(message.task) { close(job, result, text) } else if text.isEmpty { finishSilently() } else { finish(result, text) }
        case .report:
            // something that was planned. It has a chat of its own
            let request = UUID().uuidString, chat = UUID()
            chats.begin(request, said: message.request ?? "", pictures: [], in: chat, at: .now)
            // if the owner is talking to us right now he reads it there; whoever holds a locked phone may be somebody else, so it is not said aloud there either
            guard !phase.isBusy, !isLocked else { return ended(request, text, hasWorked: message.hasWorked == true) }
            (wasSpoken, heard, own, talkedIn) = (false, message.request ?? "", request, chat)
            phase = .working
            finish(message.hasWorked == true ? .landed : .failed, text)
        }
    }

    /// Shows for whom something is done from now on. While he is at something himself it is turned away.
    private func welcome(_ message: FromMac) {
        guard let id = message.task, let name = message.text, let request = message.request else { return }
        guard !phase.isBusy, errand == nil, behind.isEmpty, telling == nil, !isListeningOn else { return link.send(.stop(id)) }
        let guest = Guest(id: id, name: name, request: request)
        talkedIn = UUID()
        chats.begin(id, said: guest.says(request), pictures: [], in: talkedIn, at: .now)
        (self.guest, heard, steps, wasSpoken) = (guest, guest.says(request), 0, false)
        // the Mac goes on to other apps, and iOS must not put this one to sleep meanwhile
        mouth.holdBreath()
        show(.working, heard)
    }

    /// Nothing is said aloud and nobody is listened to: whoever asked reads the answer on the Mac.
    private func seeOff(_ guest: Guest, _ message: FromMac) {
        let (text, hasWorked) = (message.text ?? "", message.type != .failed)
        self.guest = nil
        show(hasWorked ? .landed : .failed, guest.says(text))
        // nothing of ours says it
        Mouth.announce(guest.says(text))
        ended(guest.id, text, hasWorked: hasWorked)
        rest(for: Self.timeToRead)
    }

    /// He wants the phone, so what is done for another program ends.
    private func dismissGuest() {
        guard let guest else { return }
        self.guest = nil
        link.send(.stop(guest.id))
        chats.ended(guest.id, Self.halted, hasWorked: false)
    }

    /// The Mac has understood what the phone can do by itself.
    private func carryOut(_ order: WireOrder?, id: String, for request: String?) {
        let isPlanned = errand == nil && job == nil
        let pairing = link.pairingID
        guard let order = order?.order(in: .current) else {
            tell(id, about: request, Task { ToMac.Outcome(isDone: false, text: "unreadable") })
            return
        }
        tell(id, about: request, Self.outcome(for: order, id: id, using: orders) { [hands, link] in
            guard link.pairingID == pairing else { return .init(isDone: false, text: "pairing changed") }
            // planned work has nothing to do with what he asked for last
            if isPlanned { hands.beginRequest() }
            hands.people.isOwnerThere = request != nil
            do {
                return .init(isDone: true, text: try await Self.$orderedFor.withValue(request) { try await hands.carryOut(order, for: .thinker) })
            } catch {
                return .init(isDone: false, text: "\(error)")
            }
        })
    }

    /// What only asks may be asked again. Everything else is done once.
    static func outcome(for order: Order, id: String, using orders: @autoclosure () -> Orders, doing work: @escaping @MainActor () async -> ToMac.Outcome) -> Task<ToMac.Outcome?, Never> {
        if order.changesNothing { return Task { await work() } }
        return orders().outcome(of: id, doing: work)
    }

    /// Says nothing if nobody knows what came of it: the Mac then tells the owner that it is not certain.
    private func tell(_ id: String, about request: String?, _ task: Task<ToMac.Outcome?, Never>) {
        let pairing = link.pairingID
        Task {
            if let outcome = await task.value, link.pairingID == pairing { send(.did(id, outcome), about: request) }
        }
    }

    private func finish(_ result: Phase, _ text: String) {
        guard phase == .working || phase == .asking else { return }
        let early = self.early.flatMap { $0.errand == errand?.id ? $0 : nil }
        self.early = nil
        let request = errand?.id.uuidString ?? own
        (errand, own) = (nil, nil)
        waiting?.cancel()
        inVain = result == .landed || followUps == 0 ? 0 : inVain + 1
        #if DEBUG
        if isRehearsing { link.send(.note("told \(text)")) }
        #endif
        show(result, text)
        if let request { ended(request, text, hasWorked: result == .landed) }
        if atOnce > 1 { beginWaiting() }
        // Keep this answer even if the status changes while its opening is being said.
        let answer = markdown
        let isSaidBySiri = siri.tell(.answered(Self.aloud(answer)))
        // an answer that is being said once more would close the loudspeaker under this one
        hearing?.cancel()
        let id = UUID()
        (telling, reading) = (id, id)
        hearing = Task {
            if isSaidBySiri {
                // once is enough
            } else if let early {
                // its opening is being said already, and is said to its end
                await early.saying.value
                guard !Task.isCancelled, telling == id else { return }
                let rest = answer.isLong ? said("Tamamı Freefall'da yazıyor.", "The rest is in Freefall.") : answer.aloud(after: early.opening)
                if !rest.isEmpty { await mouth.say(rest) }
            } else {
                await mouth.say(Self.aloud(answer))
            }
            guard !Task.isCancelled, telling == id else { return }
            reading = nil
            // time to read it before a job that went on meanwhile is there again
            if job != nil { try? await Task.sleep(for: .seconds(3)) }
            guard !Task.isCancelled, telling == id else { return }
            telling = nil
            await listenOn(orRestFor: Self.timeToRead)
        }
    }

    /// Nobody wants to listen to a whole summary, and he may be in another app.
    private static func aloud(_ answer: Markdown) -> String {
        let opening = answer.opening
        return answer.isLong ? said("\(opening) Tamamı Freefall'da yazıyor.", "\(opening) The rest is in Freefall.") : answer.aloud
    }

    /// A page that moved or a button that was pressed is its own answer. It is no past request either, to be asked for again.
    private func finishSilently() {
        guard phase == .working || phase == .asking else { return }
        if let request = (errand?.id.uuidString ?? own).map(number) {
            chats.ended(request, localized("Tamam"), hasWorked: true)
            trails.drop(request)
        }
        (errand, own) = (nil, nil)
        waiting?.cancel()
        show(.landed, localized("Tamam"))
        if atOnce > 1 { beginWaiting() }
        if !siri.tell(.answered(localized("Tamam"))) { Mouth.announce(localized("Tamam")) }
        guard !comeForward() else { return }
        inVain = 0
        // "aşağı kaydır" is mostly said more than once
        hearing = Task { await listenOn(orRestFor: .seconds(1)) }
    }

    // MARK: jobs

    /// What the phone does by itself for these words. As long as there is a job, "vazgeç" is meant for that.
    func order(for words: String) -> Order? {
        switch Language.now {
        case .turkish:
            let order = reflex.order(for: words, now: .now)
            return order == .undo && job != nil && !words.localizedLowercase.contains("geri") ? nil : order
        // in English only "undo" and "take that back" are understood as that, which mean nothing else
        case .english: return englishReflex.order(for: words, now: .now)
        }
    }

    /// Whether the sentence may be taken as over after a short pause once these words are an order. In Turkish the verb comes last and
    /// closes it. In English what was said so far may already be one, "set an alarm for seven" before "tomorrow", so there only what
    /// hardly goes on ends early.
    static func endsEarly(_ order: Order) -> Bool {
        guard Language.now == .english else { return true }
        return switch order {
        case .fact, .chance: true
        default: false
        }
    }

    /// The request that goes on with the job in the agent of this app, or that has begun it.
    @ObservationIgnored private var goesOn: String?

    /// Whether news of this request are news of the job.
    private func isJob(_ request: String?) -> Bool { request != nil && job != nil && (request == job?.id || request == goesOn) }

    /// Under which number a request stands in its chat: a job has the one that it began with, whatever he has said since to go on with it.
    private func number(of request: String) -> String { isJob(request) ? job?.id ?? request : behind.first { $0.id == request }?.number ?? request }

    /// The request at which the agent in this app is goes on with this job, or has begun it.
    private func goOn(_ request: String, with job: Job?) {
        guard let job, here.isAt(request) || isToldApart else { return }
        goesOn = request
        become(request, job.id)
    }

    /// From now on it stands in its chat under the number of its job.
    private func become(_ request: String, _ job: String) {
        guard job != request else { return }
        chats.become(request, job)
        trails.become(request, job)
    }

    /// The job, as long as it is what the app is about.
    var shownJob: Job? { (phase == .working || phase == .asking) && heard == job?.request ? job : nil }

    /// Whether the owner is talking to us, waits for something else or is being told something.
    private func isBusy(besides job: Job) -> Bool {
        phase == .listening || isListeningOn || telling != nil || reading != nil || (errand.map { ![job.id, goesOn].contains($0.id.uuidString) } ?? false)
    }

    /// Whether it is what he has said last.
    private func isAsked(for job: Job) -> Bool { wasSpoken && (errand.map { [job.id, goesOn].contains($0.id.uuidString) } ?? false) }

    /// How far a job is, for its chat.
    private func write(down news: Job) {
        chats.takeUp(news.id, said: news.request)
        chats.parts(news.id, news.steps)
        // one of several parts has no picture yet
        if news.steps.count > 1 { trails.drop(news.id) }
        if let need = news.need { chats.asked(news.id, need) }
    }

    /// How far a job is now, and what the owner has to do for it to go on. Nil: there is none any more.
    private func look(at news: Job?) {
        guard let news else {
            // of several each comes to an end of its own, and this may be about all but the one before him
            guard !isToldApart else { return }
            if shownJob != nil { stop() } else { job = nil }
            return
        }
        // nobody goes on speaking without a call while there is a job. After one that he has just asked for aloud he may, and behind other apps iOS opens
        // no microphone again
        if !isAsked(for: news) { ear.release() }
        // it was stopped while the Mac could not hear it
        left.removeAll { $0.id.uuidString == news.id }
        guard !stopped.contains(news.id) || goesOn != nil && goesOn == errand?.id.uuidString else {
            // while the Mac does what he asked for since, a stop would end that. It tells of the job once more afterwards
            if errand == nil { link.send(.stop(news.id)) }
            return
        }
        let isNew = job?.id != news.id && news.hasJustBegun
        job = news
        write(down: news)
        guard !isBusy(besides: news) else { return }
        talkedIn = chats.chat(of: news.id) ?? talkedIn
        if shownJob == nil {
            heard = news.request
            mouth.holdBreath()
        }
        if let need = news.need {
            if need != inquiry {
                endDecision()
                askedBy = nil
                put(need)
            }
        } else {
            show(.working, news.progress ?? (phase == .working ? status : news.request))
            if isNew, !siri.isWaiting {
                Task { await mouth.say(localized("Bunu \(news.steps.count) adımda yapıyorum.")) }
            } else if let progress = news.progress {
                narrate(progress)
            }
        }
    }

    /// Shows the job again once the owner wants nothing else. False if there is none, or if it stands still.
    private func returnToJob() -> Bool {
        // one that asks him something before one that goes on
        if job?.need == nil, let at = resting.lastIndex(where: { $0.need != nil }) ?? (job == nil ? resting.indices.last : nil) {
            let next = resting.remove(at: at)
            if let job { resting.append(job) }
            job = next
        }
        guard let job, isScreenInReach || isRestingHere else { return false }
        phase = .idle
        look(at: job)
        return true
    }

    private func close(_ job: Job, _ result: Phase, _ text: String) {
        self.job = nil
        // if the owner is busy with something else, he reads it in its chat
        guard !isBusy(besides: job) else { return ended(job.id, text, hasWorked: result == .landed) }
        talkedIn = chats.chat(of: job.id) ?? talkedIn
        // or he asked for that long ago, or never
        wasSpoken = isAsked(for: job)
        heard = job.request
        phase = .working
        // what went on by itself has no errand any more
        (errand, own) = (nil, job.id)
        finish(result, text)
    }

    /// The owner does not want this chat any more. What is under way in it ends.
    func remove(_ chat: ChatSummary.ID) {
        stop(in: chat)
        for request in chats.requests(of: chat) { trails.drop(request) }
        chats.remove(chat)
    }

    /// Has whoever thinks name the moments of this request, once, for its picture. Not while he wants something else: that goes first.
    func recount(_ turn: UUID) {
        guard !phase.isBusy else { return }
        if isInThisApp {
            guard let trail = trails.ask(turn: turn) else { return }
            Task { if let answer = await here.recount(trail.recount) { take(answer) } }
        } else if link.isConnected, link.recounts, let trail = trails.ask(turn: turn) {
            link.send(.recount(trail.recount))
        }
    }

    /// What the Mac has forgotten is not to be read here either.
    private func forget(_ forgotten: Forgotten) {
        chats.forget(forgotten)
        unheard.removeAll { forgotten.concerns($0.words) || forgotten.concerns($0.answer) }
        trails.forget(forgotten)
        hands.people.forget(forgotten)
    }

    /// If they cannot be read now, the next time they can: on a phone that nobody has unlocked since it started the key and the files are shut.
    private func openChats() {
        guard !chats.isOpen else { return }
        let past: [Turn]
        switch Self.file.read() {
        case let .content(turns): past = turns
        case .nothing: past = []
        case .notNow: return
        }
        do {
            let place = try BookPlace.open(folder: .applicationSupportDirectory.appending(path: "Agent"), entry: .keychain)
            try chats.open(ChatShelf(in: .applicationSupportDirectory.appending(path: "Chats"), secret: place.key), past: past)
            try Self.file.erase()
        } catch { link.send(.note("the chats are shut: \(error)")) }
    }

    /// Until the Mac tells it anew.
    private func showLastSeen() {
        guard case let .content(seen) = LastSeen.file.read() else { return }
        lastSeen = seen
        planBook = PlanBook(saved: seen.savedPlans)
        memory.show(seen.memory)
        brains.show(seen.brain, seen.brains)
    }

    private func keepLastSeen() { keep(lastSeen, in: LastSeen.file) }

    /// One after another, and never while somebody waits for an answer.
    private func keep<Content: Codable & Sendable>(_ content: Content, in file: KeptFile<Content>) {
        saving = Task { [saving] in
            await saving?.value
            do { try await file.write(content) } catch { link.send(.note("not written down: \(error)")) }
        }
    }

    /// What of a question is said aloud. Whoever holds a locked phone may be somebody else, so there only that there is a question is
    /// said: no place, no content, no name. The island still shows the whole question.
    nonisolated static func spoken(_ inquiry: Inquiry, isLocked: Bool) -> String {
        guard !isLocked else { return localized("Sana bir sorum var.") }
        let content = inquiry.content.trimmingCharacters(in: ["."])
        return "\(inquiry.place). \(content). \(inquiry.question)"
    }

    fileprivate func put(_ inquiry: Inquiry) {
        vaultTrouble = nil
        self.inquiry = inquiry
        show(.asking, inquiry.question)
        if siri.tell(.asks(Self.spoken(inquiry, isLocked: isLocked))) {
            asking = nil
            return
        }
        asking = Task {
            // he may have answered it already
            guard phase == .asking, self.inquiry == inquiry else { return }
            // the lock is read when the words are about to be said, not when the question arrived
            await mouth.say(Self.spoken(inquiry, isLocked: isLocked))
        }
    }

    /// The question being said, and what follows if he does not answer.
    @ObservationIgnored private var asking: Task<Void, Never>?
    @ObservationIgnored private var reminder: Task<Void, Never>?

    /// Puts a question for whose answer the Mac waits only for a while, and once more if he says nothing. The microphone is closed as long as it
    /// stands there: whoever begins to speak ends it.
    fileprivate func inquire(_ inquiry: Inquiry) {
        put(inquiry)
        let start = ContinuousClock.now
        reminder?.cancel()
        reminder = Task { [asking] in
            await asking?.value
            guard let due = Reminder.due(spoken: .now - start) else { return }
            try? await Task.sleep(until: start + due)
            guard !Task.isCancelled, phase == .asking, self.inquiry?.id == inquiry.id else { return }
            island.askOnceMore()
            Nudge.waits()
            // what he listens to is not talked into, and he has felt it
            let isOtherSoundPlaying = AVAudioSession.sharedInstance().isOtherAudioPlaying
            link.send(.note("asked once more, \(isOtherSoundPlaying ? "without a word, because something else is playing" : "aloud")"))
            if !isOtherSoundPlaying { await mouth.say(isLocked ? Self.spoken(inquiry, isLocked: true) : inquiry.question) }
        }
    }

    fileprivate func show(_ phase: Phase, _ text: String) {
        // whatever takes the place of a question ends it
        if phase != .asking { endDecision() }
        // the steps say more than this one word
        if phase == .working, self.phase != .working, !(Mouth.saysSteps && Mouth.isLoud) { Mouth.announce(phase.title) }
        // no request came of what he said, or it is over
        if phase != .listening, phase != .working { here.forget() }
        if phase == .idle { siri.tell(.stopped) }
        // he has called again
        if phase == .listening { siri.tell(.underway) }
        self.phase = phase
        status = text
        if phase != .asking { inquiry = nil }
        guard phase != .idle else { return }
        if phase != .working { doing = nil }
        var state = IslandState(phase: phase, text: markdown.opening, altitude: altitude, inquiry: inquiry, outfit: Wardrobe.outfit, doing: doing)
        state.asker = inquiry == nil ? nil : asker
        if let problem = island.show(state) { link.send(.note("no island: \(problem)")) }
    }

    /// Says a step that stands in the island, if he wants to hear them. The work goes on meanwhile.
    private func narrate(_ text: String) {
        guard Mouth.saysSteps, Mouth.isLoud, !siri.isWaiting, var next = narration.step(text, in: phase, isAnotherSaid: mouth.isSaying) else { return }
        Task {
            while true {
                // it may be over before the voice has begun
                if phase == .working { await mouth.say(next) }
                guard let newer = narration.said(in: phase, isAnotherSaid: mouth.isSaying) else { return }
                next = newer
            }
        }
    }

    private static var place: String {
        switch UIApplication.shared.applicationState {
        case .active: "in front"
        case .inactive: "inactive"
        case .background: "in the background"
        @unknown default: "somewhere"
        }
    }

    private nonisolated static let file = KeptFile<[Turn]>("past.json")
}

#if DEBUG
extension Assistant {
    /// Stays in one state for a while, to see what it looks like behind other apps, too. With a "+" after its name the island
    /// opens after some seconds, with a "!" it is to stay open.
    func rehearseState(_ name: String) {
        guard let state = Phase(rawValue: name.trimmingCharacters(in: ["+", "!"])) else { return }
        fallSilent()
        heard = "App Store'da Spotify sayfasını aç"
        mouth.holdBreath()
        hearing = Task {
            // a Live Activity can only begin once the app is really in front
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled else { return }
            show(state, state == .listening ? heard : state == .working ? "App Store açılıyor" : "Yarın Oulu'da kar var. En yüksek 2°, en düşük -1°. Öğleden sonra rüzgâr artıyor, akşama doğru diniyor ve gece hava açıyor.")
            if name.hasSuffix("+") {
                try? await Task.sleep(for: .seconds(3))
                island.open()
            }
            if name.hasSuffix("!") {
                // time to open another app in front of ours, which would fall asleep there otherwise
                let time = UIApplication.shared.beginBackgroundTask()
                try? await Task.sleep(for: .seconds(4))
                link.send(.note(await island.stay(for: 20)))
                UIApplication.shared.endBackgroundTask(time)
            }
            try? await Task.sleep(for: .seconds(240))
            guard !Task.isCancelled else { return }
            stop()
        }
    }

    /// Shows a question that nobody asked, to see what it looks like.
    func rehearseInquiry() {
        guard !phase.isBusy else { return }
        let request = UUID().uuidString
        heard = "Ali'ye geliyorum yaz"
        talkedIn = UUID()
        chats.begin(request, said: heard, pictures: [], in: talkedIn, at: .now)
        hearing = Task {
            // a Live Activity can only begin once the app is really in front
            try? await Task.sleep(for: .seconds(1))
            show(.working, "WhatsApp açılıyor")
            mouth.holdBreath()
            try? await Task.sleep(for: .seconds(4))
            let question = Inquiry(question: "Göndereyim mi?", place: "Ali, WhatsApp", content: "Yarın akşam yedide sizde oluruz, gelirken bir şey getirelim mi?", yes: "Gönder", no: localized("Vazgeç"))
            askedBy = request
            chats.asked(request, question)
            inquire(question)
            // long enough to be asked once more
            try? await Task.sleep(for: .seconds(35))
            stop()
            if let chat = chats.chat(of: request) { chats.remove(chat) }
        }
    }

    /// The same for the next time it listens, however that begins.
    func rehearseNext(_ sentence: String, for key: Key) async {
        guard link.isPaired(with: key), !phase.isBusy, let speech = try? await mouth.record(sentence, as: .mert) else { return }
        ear.rehearsal = (speech, { [link] in link.send(.note("last word said")) })
    }

    /// Has one of the voices say a sentence and listens to it as if it came from the microphone: the whole way from the
    /// first word to the answer. For tests, and only for our own Mac.
    func rehearseHearing(_ sentence: String) { rehearseTalk([sentence]) }

    /// The same with a whole talk: he has called only for the first sentence, and says the others when he is listened to after an answer.
    func rehearseTalk(_ sentences: [String]) {
        guard !phase.isBusy, let sentence = sentences.first else { return }
        Task {
            do {
                var talk: [[Float]] = []
                for next in sentences.dropFirst() { talk.append(try await mouth.record(next, as: .mert)) }
                rehearsedTalk = talk
                let speech = try await mouth.record(sentence, as: .mert)
                ear.rehearsal = (speech, { [link] in link.send(.note("last word said")) })
                let clock = ContinuousClock()
                let start = clock.now
                try await listen()
                isRehearsing = true
                link.send(.note("open after \((clock.now - start) / .milliseconds(1)) ms, \(Double(speech.count) / Speaker.rate) s of speech"))
            } catch {
                link.send(.note("cannot rehearse hearing: \(error)"))
            }
        }
    }

    /// Whether English words are heard better with a language model of our own.
    func rehearseWords() {
        guard !phase.isBusy else { return }
        Task { await RehearsedWords.run(record: { try await mouth.record($0, as: .mert) }, tell: { link.send(.note($0)) }) }
    }

    /// As if he had turned the switch "Mac olmadan çalış", whether the phone could do without a Mac or not.
    func rehearseAlone(_ alone: Alone) { self.alone = alone }

    /// As if he had called and said this, or pressed the key of a chat for it. No microphone is opened.
    func rehearseSaid(_ words: String, to chat: ChatSummary.ID? = nil) {
        makeRoom(for: chat)
        turnToOwner()
        (wasSpoken, heard) = (true, words)
        handOver()
    }

    /// As if the phone itself had to ask him something for this request, such as whom he means.
    func rehearseDecision(_ inquiry: Inquiry, for request: String) async -> Bool? {
        await Self.$orderedFor.withValue(request) { await decide(inquiry, until: .now + .seconds(30)) }
    }

    /// As if iOS had ended the app and he opened it again.
    func rehearseReturn() {
        (job, inquiry, heard) = (nil, nil, "")
        show(.idle, "")
        cameToFront()
    }

    /// Has the agent in this app do it, although there is a Mac, which has to stay out meanwhile (`tools/here.sh`). `words`: the sentence and what a
    /// made-up model answers, one after the other, parted by "|"; within an answer " // " begins a new line.
    func rehearseHere(_ words: String) {
        let parts = words.split(separator: "|").map { $0.trimmingCharacters(in: .whitespaces) }
        guard let sentence = parts.first, !phase.isBusy else { return }
        let (isAlone, work) = (here.isAlone, here.work)
        Task {
            let model = parts.count > 1 ? try? RehearsedModel(says: parts.dropFirst().map { $0.replacing(" // ", with: "\n") }, after: .seconds(1)) : nil
            here.rehearsedModel = await model?.address()
            here.isAlone = { true }
            here.work = { [link] op in
                let start = ContinuousClock.now
                let reply = await work(op)
                let name = op.firstMatch(of: /"op":"([a-z_]+)"/)?.1 ?? "?"
                link.send(.note("here: \(name) \((ContinuousClock.now - start) / .milliseconds(1)) ms, app is \(Self.place)"))
                return reply
            }
            defer { (here.isAlone, here.work, here.rehearsedModel) = (isAlone, work, nil) }
            let start = ContinuousClock.now, before = os_proc_available_memory()
            ask(sentence)
            // begun a moment later, and over when nobody has it any more
            for _ in 0..<50 where !here.isBusy && phase.isBusy { try? await Task.sleep(for: .milliseconds(20)) }
            while here.isBusy { try? await Task.sleep(for: .milliseconds(50)) }
            model?.end()
            let taken = (before - os_proc_available_memory()) / 1_048_576
            link.send(.note("here: over after \((ContinuousClock.now - start) / .milliseconds(1)) ms, \(phase), asked the model \(model?.questions ?? 0) times, \(taken) MB more in use"))
        }
    }

    /// Hears a sentence that nobody says, word by word at the speed of speech. For tests, and only for our own Mac.
    func rehearse(_ sentence: String) {
        guard !phase.isBusy else { return }
        turnToOwner()
        mouth.holdBreath()
        hearing = Task {
            for word in sentence.split(separator: " ") {
                try? await Task.sleep(for: .milliseconds(220))
                hear(heard + (heard.isEmpty ? "" : " ") + word)
            }
            // as in `follow`: the Mac may say meanwhile that it knows this
            let clock = ContinuousClock()
            let lastWord = clock.now
            while case let time = clock.now - lastWord, !Ending(isEmpty: false, isClear: isClear, sinceWord: time, sinceVoice: time, isQuiet: true, patience: Ending.patience).isOver {
                try? await Task.sleep(for: .milliseconds(100))
            }
            handOver()
        }
    }
}
#endif
