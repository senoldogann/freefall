#if os(macOS)
import AppKit
import Metal
import QuartzCore
import SwiftUI

/// Photographs a view as Core Animation draws it, with real glass and scroll views, from a window that is never shown.
///
/// `ImageRenderer` cannot do this: it leaves out glass together with everything on it.
@MainActor
public final class Camera {
    public enum Failure: Error {
        case noGraphics
        case noPicture(CGSize)
    }

    private let device: any MTLDevice
    private let queue: any MTLCommandQueue
    private let space: CGColorSpace

    public init() throws {
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue(), let space = CGColorSpace(name: CGColorSpace.sRGB) else {
            throw Failure.noGraphics
        }
        self.device = device
        self.queue = queue
        self.space = space
        NSApplication.shared.setActivationPolicy(.prohibited)
    }

    public func photograph(_ view: some View, size: CGSize, scale: CGFloat, isDark: Bool) throws -> CGImage {
        let layer = try layer(of: view, size: size, isDark: isDark)
        layer.anchorPoint = .zero
        layer.position = .zero
        layer.transform = CATransform3DMakeScale(scale, scale, 1)
        let root = CALayer()
        root.frame = CGRect(x: 0, y: 0, width: size.width * scale, height: size.height * scale)
        root.addSublayer(layer)
        return try read(develop(root))
    }

    private func layer(of view: some View, size: CGSize, isDark: Bool) throws -> CALayer {
        let frame = CGRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: isDark ? .darkAqua : .aqua)
        let host = NSHostingView(rootView: view)
        host.frame = frame
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        guard let layer = host.layer else { throw Failure.noPicture(size) }
        window.contentView = nil
        layer.removeFromSuperlayer()
        return layer
    }

    /// A renderer of its own for every picture: one that is used again shows the picture before.
    private func develop(_ root: CALayer) throws -> any MTLTexture {
        let kind = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: Int(root.bounds.width), height: Int(root.bounds.height), mipmapped: false)
        kind.usage = [.renderTarget, .shaderRead]
        kind.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: kind) else { throw Failure.noPicture(root.bounds.size) }
        let renderer = CARenderer(mtlTexture: texture, options: [kCARendererColorSpace: space, kCARendererMetalCommandQueue: queue])
        renderer.layer = root
        renderer.bounds = root.bounds
        CATransaction.flush()
        renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
        renderer.addUpdate(renderer.bounds)
        renderer.render()
        renderer.endFrame()
        let end = queue.makeCommandBuffer()
        end?.commit()
        end?.waitUntilCompleted()
        return texture
    }

    /// Reads from the last line to the first, because Core Animation counts from below.
    private func read(_ texture: any MTLTexture) throws -> CGImage {
        let (width, height, row) = (texture.width, texture.height, texture.width * 4)
        var pixels = Data(count: row * height)
        pixels.withUnsafeMutableBytes { bytes in
            guard let start = bytes.baseAddress else { return }
            for line in 0..<height {
                texture.getBytes(start + line * row, bytesPerRow: row, from: MTLRegionMake2D(0, height - 1 - line, width, 1), mipmapLevel: 0)
            }
        }
        let layout = CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        guard let provider = CGDataProvider(data: pixels as CFData),
              let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: row, space: space, bitmapInfo: layout, provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { throw Failure.noPicture(CGSize(width: width, height: height)) }
        return image
    }
}
#endif
