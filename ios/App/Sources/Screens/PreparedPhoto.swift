// A photo of the person made ready before it leaves the device: small, as plain WebP, without where and when it
// was taken, and with the colour of the menu over it. As web/src/scene/photo.ts.
import AnarchyShared
import ImageIO
import UIKit
import libwebp

/// The qualities tried, before the picture is made half as big.
private let qualities: [Float] = [80, 60, 40]
/// The side of the picture its colour is worked out of.
private let sampled = 32

struct PreparedPhoto: Sendable {
    var file: URL
    var color: String
    var image: UIImage

    /// Away from the screen's work. Nothing when it cannot be opened or written small.
    static func make(_ data: Data) async -> PreparedPhoto? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        var longest = PhotoLimits.longest
        while longest >= sampled {
            let asked: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: longest,
            ]
            guard let small = CGImageSourceCreateThumbnailAtIndex(source, 0, asked as CFDictionary),
                let whole = bytes(of: small, width: small.width, height: small.height),
                let sample = bytes(of: small, width: sampled, height: sampled)
            else { return nil }
            for quality in qualities {
                guard let written = webp(whole, width: small.width, height: small.height, quality: quality) else {
                    return nil
                }
                if written.count <= PhotoLimits.most {
                    let points = stride(from: 0, to: sample.count, by: 4).map { at in point(sample, at) }
                    let file = URL.temporaryDirectory.appending(path: "background-\(newId()).webp")
                    guard (try? written.write(to: file)) != nil else { return nil }
                    return PreparedPhoto(file: file, color: menuColor(of: points), image: UIImage(cgImage: small))
                }
            }
            longest /= 2
        }
        return nil
    }

    /// The colour of one point, as it is written.
    private static func point(_ bytes: [UInt8], _ at: Int) -> UInt32 {
        let red = UInt32(bytes[at])
        let green = UInt32(bytes[at + 1])
        let blue = UInt32(bytes[at + 2])
        return red << 16 | green << 8 | blue
    }

    /// Only the points, in the colours every screen shows, over white where the picture is seen through.
    private static func bytes(of image: CGImage, width: Int, height: Int) -> [UInt8]? {
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = bytes.withUnsafeMutableBytes { room -> Bool in
            guard let space = CGColorSpace(name: CGColorSpace.sRGB),
                let context = CGContext(
                    data: room.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
            else { return false }
            let whole = CGRect(x: 0, y: 0, width: width, height: height)
            context.setFillColor(UIColor.white.cgColor)
            context.fill(whole)
            context.draw(image, in: whole)
            return true
        }
        guard drawn else { return nil }
        // The byte not used says the point is solid, as the writer of WebP reads it.
        for at in stride(from: 3, to: bytes.count, by: 4) { bytes[at] = 255 }
        return bytes
    }

    /// The system reads WebP and does not write it.
    private static func webp(_ pixels: [UInt8], width: Int, height: Int, quality: Float) -> Data? {
        var written: UnsafeMutablePointer<UInt8>?
        let size = pixels.withUnsafeBufferPointer { points in
            WebPEncodeRGBA(
                points.baseAddress, Int32(width), Int32(height), Int32(width * 4), quality, &written)
        }
        guard size > 0, let written else { return nil }
        defer { WebPFree(written) }
        return Data(bytes: written, count: Int(size))
    }
}
