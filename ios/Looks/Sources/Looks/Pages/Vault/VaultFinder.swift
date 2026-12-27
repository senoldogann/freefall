import SwiftUI

/// What the camera sees while a card is read. Here it is drawn, with an invented card.
struct VaultFinder: View {
    @Environment(\.look) private var look

    var body: some View {
        let shape = look.corners[\.card]
        ZStack {
            LinearGradient(colors: [Shade(0x3B4046, opacity: 1).color, Shade(0x15181C, opacity: 1).color], startPoint: .topLeading, endPoint: .bottomTrailing)
            SampleCard().rotationEffect(.degrees(-2)).shadow(color: .black.opacity(0.5), radius: 14, y: 10)
            Brackets().stroke(.white, style: StrokeStyle(lineWidth: 4, lineCap: .round, lineJoin: .round)).frame(width: 318, height: 206)
        }
        .frame(height: 262)
        .overlay(alignment: .bottom) {
            Label { Text("Kart okundu") } icon: { Sign(.check) }
                .labelStyle(.titleAndIcon)
                .typeset(\.label)
                .dynamicTypeSize(.large)
                .foregroundStyle(.white)
                .padding(.bottom, 5)
        }
        .clipShape(shape)
        .accessibilityElement()
        .accessibilityLabel("Kamera")
    }
}

private struct SampleCard: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(verbatim: "Örnek Banka").font(.system(size: 17, weight: .bold))
                Spacer()
                Text(verbatim: "ÖRNEK").font(.system(size: 13, weight: .semibold)).opacity(0.7)
            }
            RoundedRectangle(cornerRadius: 5).fill(Shade(0xD9C489, opacity: 1).color).frame(width: 38, height: 28).padding(.top, 16)
            Text(verbatim: "0000 1234 5678 9010").font(.system(size: 20, weight: .medium, design: .monospaced)).padding(.top, 14)
            Spacer(minLength: 0)
            HStack {
                Text(verbatim: "DENİZ ÖRNEK")
                Spacer()
                Text(verbatim: "09/30")
            }
            .font(.system(size: 13, weight: .medium))
        }
        .foregroundStyle(.white)
        .padding(18)
        // a picture of a card, whose print does not grow with the letters of the phone
        .dynamicTypeSize(.large)
        .frame(width: 286, height: 176)
        .background(LinearGradient(colors: [Shade(0x35548A, opacity: 1).color, Shade(0x1B2C4D, opacity: 1).color], startPoint: .top, endPoint: .bottom), in: .rect(cornerRadius: 13))
    }
}

/// The four corners of the frame.
private struct Brackets: Shape {
    func path(in rect: CGRect) -> Path {
        let arm: CGFloat = 26
        return Path { path in
            for (corner, x, y) in [(CGPoint(x: rect.minX, y: rect.minY), 1.0, 1.0), (CGPoint(x: rect.maxX, y: rect.minY), -1, 1), (CGPoint(x: rect.maxX, y: rect.maxY), -1, -1), (CGPoint(x: rect.minX, y: rect.maxY), 1, -1)] {
                path.addLines([CGPoint(x: corner.x + arm * x, y: corner.y), corner, CGPoint(x: corner.x, y: corner.y + arm * y)])
            }
        }
    }
}
