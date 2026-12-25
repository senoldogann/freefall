import SwiftUI

/// Leads a number from its old to its new value at a pace of its own and draws every step of the way. So the edge of a drop can
/// go on moving when the drop itself has come to rest.
struct InkFlow<Content: View>: View {
    let value: Double
    let pace: Animation
    @ViewBuilder let content: (Double) -> Content

    var body: some View { InkStep(value: value, content: content).animation(pace, value: value) }
}

@Animatable
private struct InkStep<Content: View>: View {
    var value: Double
    @AnimatableIgnored let content: (Double) -> Content

    var body: some View { content(value) }
}
