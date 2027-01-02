import SwiftUI

/// The distances of a chat, in points whatever size the letters have. From T3 Code.
enum ChatSpace {
    static let margin: CGFloat = 20
    /// What he says keeps this far from the left.
    static let saidMargin: CGFloat = 56
    static let trailing: CGFloat = 16
    /// Between a sign and its text.
    static let sign: CGFloat = 6
}

/// What he said or wrote.
struct SaidRow: View {
    let text: String
    let pictures: [ChatPicture]
    let load: @MainActor (ChatPicture) async -> Data?
    let open: (ChatPicture) -> Void
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .trailing, spacing: 6) {
            if !pictures.isEmpty {
                HStack(spacing: 6) {
                    ForEach(pictures) { picture in
                        Button { open(picture) } label: {
                            Color.clear
                                .frame(maxWidth: 96, maxHeight: 96)
                                .aspectRatio(1, contentMode: .fit)
                                .overlay { ChatPictureImage(picture: picture, load: load).scaledToFill() }
                                .background(.card)
                                .clipShape(look.corners[\.chip])
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(picture.name)
                        .accessibilityAddTraits(.isImage)
                    }
                }
            }
            if !text.isEmpty {
                Text(text)
                    .chat(.said)
                    .textSelection(.enabled)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 10)
                    .background(.quiet, in: look.corners[\.button])
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.leading, ChatSpace.saidMargin)
        .padding(.trailing, ChatSpace.trailing)
        .padding(.top, 14)
        .padding(.bottom, 6)
        .accessibilityElement(children: .contain)
    }
}

/// A quiet row: a sign, what was done, and at the end whether there is more.
struct StepLine<Words: View>: View {
    let glyph: Glyph
    /// Nil if it is as quiet as the words.
    let tint: Ink?
    /// Nil if nothing opens.
    let isOpen: Bool?
    @ViewBuilder let words: Words
    @Environment(\.chatScale) private var scale

    var body: some View {
        HStack(alignment: .top, spacing: ChatSpace.sign) {
            Group { if let tint { ChatSign(glyph: glyph, cut: .step).foregroundStyle(tint) } else { ChatSign(glyph: glyph, cut: .step) } }
            words.frame(maxWidth: .infinity, alignment: .leading)
            if let isOpen {
                ChatSign(glyph: .unfold, cut: .small).rotationEffect(.degrees(isOpen ? 180 : 0)).frame(width: 16 * max(scale, 1))
            }
        }
        .foregroundStyle(.soft)
        .padding(.vertical, 6.5)
        .padding(.leading, ChatSpace.margin - 1)
        .padding(.trailing, ChatSpace.trailing)
        .contentShape(.rect)
    }
}

/// What was done, folded into one row that a touch opens, what goes on right now, and what the agent looked at.
struct StepsRow: View {
    let run: ChatRun
    let isOpen: Bool
    let toggle: () -> Void
    let load: @MainActor (ChatPicture) async -> Data?
    let open: (ChatPicture) -> Void
    @Environment(\.isChatTall) private var isTall

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if run.isFolded {
                Button(action: toggle) {
                    StepLine(glyph: run.glyph, tint: nil, isOpen: isOpen) { 
                        // a number stays with what it counts
                        Text(run.sentence.replacing(#/\d /#) { "\($0.output.dropLast())\u{A0}" }).chat(.fold).lineLimit(isOpen || isTall ? nil : 2)
                    }
                }
                .buttonStyle(.plain)
                .accessibilityValue(isOpen ? localized("Açık") : localized("Kapalı"))
                .accessibilityHint(localized("Adımları gösterir"))
            }
            if !run.isFolded || isOpen {
                ForEach(run.done) { DoneStep(step: $0) }
                    .padding(.leading, run.isFolded ? 12 : 0)
                    .transition(.opacity)
            }
            if !shown.isEmpty {
                ChatPictureGrid(pictures: shown, load: load, open: open)
                    .padding(.leading, ChatSpace.trailing)
                    .padding(.trailing, ChatSpace.trailing)
                    .padding(.vertical, 6)
            }
            if let live = run.live { LiveLine(glyph: live.doing.glyph, text: live.text) }
        }
    }

    /// Folded it shows the two that came last.
    private var shown: [ChatPicture] { isOpen ? run.pictures : Array(run.pictures.suffix(2)) }
}

private struct DoneStep: View {
    let step: ChatStep

    var body: some View {
        let hasFailed = step.state == .failed
        StepLine(glyph: step.doing.glyph, tint: hasFailed ? .danger : nil, isOpen: nil) {
            Text(hasFailed ? localized("Olmadı: \(step.text)") : step.text).chat(.step)
        }
        .accessibilityElement(children: .combine)
    }
}

/// What goes on right now: a light runs over it from time to time.
struct LiveLine: View {
    let glyph: Glyph
    let text: String

    var body: some View {
        line
            .foregroundStyle(.soft)
            .overlay { line.foregroundStyle(.ink).mask { Shimmer() }.accessibilityHidden(true) }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.updatesFrequently)
    }

    private var line: some View {
        HStack(alignment: .top, spacing: ChatSpace.sign) {
            ChatSign(glyph: glyph, cut: .step)
            Text(text).chat(.step).contentTransition(.opacity).frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, 6.5)
        .padding(.leading, ChatSpace.margin - 1)
        .padding(.trailing, ChatSpace.trailing)
    }
}

/// When the light over a live row goes on: twelve steps, then a rest, so that nothing is drawn in every frame. Times from T3 Code.
struct ShimmerBeat: TimelineSchedule {
    static let steps = 12
    private static let sweep = 1.35
    private static let pause = 1.45

    /// How far it is at this time, 0 to `steps`. At both ends nothing of it is to be seen.
    static func step(at time: Double) -> Int { min(Int(time.truncatingRemainder(dividingBy: sweep + pause) / (sweep / Double(steps)) + 0.01), steps) }

    func entries(from start: Date, mode: TimelineScheduleMode) -> AnyIterator<Date> {
        let round = Self.sweep + Self.pause, beat = Self.sweep / Double(Self.steps)
        var next = start
        return AnyIterator {
            defer {
                let time = next.timeIntervalSinceReferenceDate, begun = (time / round + 0.0001).rounded(.down) * round
                let step = Self.step(at: time)
                next = Date(timeIntervalSinceReferenceDate: step >= Self.steps ? begun + round : begun + Double(step + 1) * beat)
            }
            return next
        }
    }
}

/// A band of light that goes over its place from time to time.
private struct Shimmer: View {
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.frozenTime) private var frozenTime

    private static let width: CGFloat = 72
    private static let light = [0, 0.12, 0.55, 1, 0.55, 0.12, 0]
    private static let places = [0, 0.15, 0.35, 0.5, 0.65, 0.85, 1]

    var body: some View {
        GeometryReader { area in
            if isStill || scenePhase == .background {
                Color.clear
            } else if let frozenTime {
                band(at: frozenTime, over: area.size.width)
            } else {
                TimelineView(ShimmerBeat()) { timeline in band(at: timeline.date.timeIntervalSinceReferenceDate, over: area.size.width) }
            }
        }
    }

    private func band(at time: Double, over width: CGFloat) -> some View {
        LinearGradient(stops: zip(Self.light, Self.places).map { .init(color: Shade(0x000000, opacity: $0).color, location: $1) }, startPoint: .leading, endPoint: .trailing)
            .frame(width: Self.width)
            .offset(x: -Self.width + CGFloat(ShimmerBeat.step(at: time)) / CGFloat(ShimmerBeat.steps) * (width + Self.width))
    }
}

/// Between rows that belong together.
struct ChatHairline: View {
    @Environment(\.pixelLength) private var hair

    var body: some View { Rectangle().fill(.line).frame(height: max(hair, 0.5)).accessibilityHidden(true) }
}

/// What was asked, and how it ended.
struct AskedRow: View {
    let inquiry: Inquiry
    let reply: ChatReply
    let isOpen: Bool
    let toggle: () -> Void
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button(action: toggle) {
                StepLine(glyph: .question, tint: nil, isOpen: isOpen) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(localized("Sordu: \(inquiry.question)")).chat(.step)
                        if isOpen {
                            ForEach([inquiry.place, inquiry.content].filter { !$0.isEmpty }, id: \.self) { Text($0).chat(.step) }
                        }
                    }
                }
            }
            .buttonStyle(.plain)
            .accessibilityValue(isOpen ? localized("Açık") : localized("Kapalı"))
            switch reply {
            case let .words(text): SaidRow(text: text, pictures: [], load: { _ in nil }, open: { _ in })
            case .yes: answer(.check, inquiry.yes)
            case .no: answer(.close, inquiry.no)
            case .none: answer(.clock, localized("Cevap gelmedi"))
            }
        }
    }

    private func answer(_ glyph: Glyph, _ text: String) -> some View {
        StepLine(glyph: glyph, tint: nil, isOpen: nil) { Text(text).chat(.fold).foregroundStyle(.ink) }.accessibilityElement(children: .combine)
    }
}

/// What one agent lets another know.
struct NoteRow: View {
    let from: String
    let to: String
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: "\(from) → \(to)").chat(.fold).accessibilityLabel(localized("\(from), \(to) için not"))
            Text(text).chat(.step).foregroundStyle(.soft)
        }
        .padding(.vertical, 2)
        .padding(.leading, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .leading) { Capsule().fill(.line).frame(width: 2) }
        .padding(.horizontal, ChatSpace.margin)
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
    }
}

/// That it did not work, and why.
struct FailedRow: View {
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: ChatSpace.sign) {
            ChatSign(glyph: .warning, cut: .answer).foregroundStyle(.warning)
            Text(text).chat(.answer).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, ChatSpace.margin - 1)
        .padding(.trailing, ChatSpace.margin)
        .padding(.top, 8)
        .padding(.bottom, 4)
        .accessibilityElement(children: .combine)
    }
}

/// Who helps with this chat, and how far each of them is.
struct HelpersCard: View {
    let helpers: [ChatHelper]
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(helpers) { helper in
                if helper.id != helpers.first?.id { ChatHairline() }
                HelperLine(helper: helper)
            }
        }
        .background(.card, in: look.corners[\.button])
        .padding(.horizontal, ChatSpace.trailing)
        .padding(.vertical, 8)
    }
}

private struct HelperLine: View {
    let helper: ChatHelper
    @Environment(\.look) private var look

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            sign
            VStack(alignment: .leading, spacing: 1) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(helper.name).chat(.strong)
                    Spacer(minLength: 0)
                    seconds.chat(.small).monospacedDigit().foregroundStyle(.soft)
                }
                Text(helper.line).chat(.step).foregroundStyle(.soft).contentTransition(.opacity)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .animation(look.motion.quick, value: helper)
        .accessibilityElement(children: .combine)
        .accessibilityValue(state)
    }

    @ViewBuilder
    private var sign: some View {
        switch helper.state {
        case .waiting: ChatSign(glyph: .clock, cut: .answer).foregroundStyle(.soft)
        case .running: ChatSpinner(cut: .answer)
        case .done: ChatSign(glyph: .check, cut: .answer).foregroundStyle(.signalText)
        case .failed: ChatSign(glyph: .close, cut: .answer).foregroundStyle(.danger)
        }
    }

    @ViewBuilder
    private var seconds: some View {
        switch helper.state {
        case let .running(since): SecondsSince(start: since)
        case let .done(seconds): Text(ChatTime.said(seconds))
        case .waiting, .failed: EmptyView()
        }
    }

    private var state: String {
        switch helper.state {
        case .waiting: localized("Sırada")
        case .running: localized("Yapılıyor")
        case .done: localized("Tamam")
        case .failed: localized("Olmadı")
        }
    }
}

/// A quarter of a ring that goes round.
private struct ChatSpinner: View {
    let cut: ChatCut
    @Environment(\.chatScale) private var scale
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        let side = cut.letters * scale * 0.9
        ZStack {
            Circle().stroke(.line, lineWidth: 2)
            TimelineView(.animation(minimumInterval: 1 / 30, paused: isStill || frozenTime != nil || scenePhase == .background)) { timeline in
                Circle().trim(from: 0, to: 0.28).stroke(.soft, style: StrokeStyle(lineWidth: 2, lineCap: .round)).rotationEffect(.degrees(Clock.seconds(at: timeline.date) * 360))
            }
        }
        .frame(width: side, height: side)
        .frame(width: 20 * max(scale, 1), height: cut.line * scale)
    }
}

/// How long something takes, in few letters.
enum ChatTime {
    static func said(_ seconds: Int) -> String {
        switch seconds {
        case ..<60: localized("\(max(seconds, 0)) sn")
        case ..<3600: localized("\(seconds / 60) dk \(seconds % 60) sn")
        default: localized("\(seconds / 3600) sa \(seconds / 60 % 60) dk")
        }
    }
}

/// Counts on by itself, and only its own few letters are drawn again.
struct SecondsSince: View {
    let start: Date

    var body: some View {
        TimelineView(.periodic(from: start, by: 1)) { timeline in Text(ChatTime.said(Int(timeline.date.timeIntervalSince(start)))) }
    }
}
