import Looks
import SwiftUI

/// The page "Ne kadar sorayım?" in every state worth a look. All names and texts are made up.
@MainActor
enum TrustSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            sample("trust", TrustState(mode: .smart, end: nil, opensWhenAsked: false), .halfHour, isOffering: false),
            sample("trust-ask", TrustState(mode: .ask, end: nil, opensWhenAsked: true), .today, isOffering: false),
            // the third mode was touched, and waits for the owner's face
            sample("trust-offer", TrustState(mode: .smart, end: nil, opensWhenAsked: false), .halfHour, isOffering: true),
            sample("trust-full", TrustState(mode: .full, end: "14.30", opensWhenAsked: true), .halfHour, isOffering: false),
            sample("trust-open", TrustState(mode: .full, end: nil, opensWhenAsked: false), .open, isOffering: false),
            PageSample("trust-table", bar: .back) { TrustTableScreen(mode: .smart) },
        ]
    }

    private static func sample(_ name: String, _ state: TrustState, _ span: TrustSpan, isOffering: Bool) -> PageSample {
        PageSample(name, bar: .back) { TrustScreen(state: state, span: .constant(span), isOffering: isOffering, actions: .none) }
    }
}
