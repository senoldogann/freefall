import SwiftUI

/// The heavy arrow, straight down, as high and as wide as its place.
struct PosterArrow: Shape {
    func path(in rect: CGRect) -> Path {
        let shaft = rect.width * 0.17, neck = rect.maxY - rect.width * 0.58
        return Path { path in
            path.addLines([
                CGPoint(x: rect.midX - shaft, y: rect.minY), CGPoint(x: rect.midX + shaft, y: rect.minY),
                CGPoint(x: rect.midX + shaft, y: neck), CGPoint(x: rect.maxX, y: neck),
                CGPoint(x: rect.midX, y: rect.maxY),
                CGPoint(x: rect.minX, y: neck), CGPoint(x: rect.midX - shaft, y: neck),
            ])
            path.closeSubpath()
        }
    }
}

/// The arrow on its way through a block: cut out of it above its edge, solid below. The app icon is the same drawing.
struct PosterDrop: Shape {
    func path(in rect: CGRect) -> Path {
        let place = { (x: CGFloat, width: CGFloat, height: CGFloat) in
            CGRect(x: rect.minX + rect.width * x, y: rect.minY, width: rect.width * width, height: rect.height * height)
        }
        return Path(place(0, 1, 0.62)).symmetricDifference(PosterArrow().path(in: place(0.13, 0.74, 0.88)))
    }
}
