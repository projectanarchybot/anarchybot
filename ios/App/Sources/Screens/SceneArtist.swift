// Draws a scene of the background into a picture, once, away from the screen's own work: scrolling moves a
// picture and draws nothing again. The shapes are those of the web, in scenes.json.
import AnarchyShared
import SwiftUI
import UIKit

/// All that one picture is made of. Two of the same make the same picture.
struct ScenePicture: Hashable, Sendable {
    var scene: String
    var night: Bool
    var frame: String
    var width: Double
    var height: Double
    /// A sky that goes on up over a place taller than the frame.
    var goesUp: Bool
    /// The name it stays under: how far down that ends and how far across. Nothing keeps no room.
    var down: Double
    var across: Double
    var pixels: Double
    var bots: Int
    var dark: Bool
    /// The photo of the person, by when it was kept, and the colour of the menu over it.
    var photo: Int64?
    var tint: String
}

/// Where the face of a bot goes on the picture.
struct FlowerHead: Sendable, Identifiable {
    var bot: Int
    var x: Double
    var y: Double
    var size: Double

    var id: Int { bot }
}

struct Painted: Sendable {
    var image: UIImage
    /// Taller than asked where something would lie behind the name.
    var height: Double
    var heads: [FlowerHead]
}

private final class Made {
    let painted: Painted

    init(_ painted: Painted) {
        self.painted = painted
    }
}

actor SceneArtist {
    static let shared = SceneArtist()

    /// Read the first time a scene is drawn, never as the app opens.
    private var drawings: [String: SceneDrawing]?
    private let made = NSCache<NSString, Made>()

    func paint(_ picture: ScenePicture, photo: UIImage?) -> Painted? {
        let key = String(describing: picture) as NSString
        if let known = made.object(forKey: key) { return known.painted }
        guard let look = sceneLooks[picture.scene]?[picture.night ? 1 : 0],
            let frame = sceneFrames[picture.frame], let drawing = read()[picture.scene], picture.width > 0
        else { return nil }
        let shapes = drawing.drawn(night: picture.night, frame: picture.frame, bots: picture.bots, photo: photo != nil)
        var height = picture.height
        if picture.goesUp && picture.down > 0 {
            let grown = picture.width / frame.width
            let above = rise(of: shapes, in: frame, from: 0, to: picture.across / grown)
            height = max(height, picture.down + above * grown)
        }
        let placing = place(frame, width: picture.width, height: height, goesUp: picture.goesUp)
        let traits = UITraitCollection(userInterfaceStyle: picture.dark ? .dark : .light)
        let format = UIGraphicsImageRendererFormat()
        format.scale = picture.pixels
        let size = CGSize(width: picture.width, height: height)
        let image = UIGraphicsImageRenderer(size: size, format: format).image { drawn in
            let context = drawn.cgContext
            if frame.sky {
                fade(
                    context, [(0, UIColor(Paint(look.skyTop))), (1, UIColor(Paint(look.skyFoot)))],
                    from: min(0, placing.y), to: height)
            }
            context.translateBy(x: placing.x, y: placing.y)
            context.scaleBy(x: placing.scale, y: placing.scale)
            for shape in shapes {
                paint(shape, in: context, photo: photo) { written in
                    if let paint = Paint(written: written) { return UIColor(paint) }
                    if written == "photo" { return Paint(written: picture.tint).map { UIColor($0) } ?? .clear }
                    return UIColor(named: written, in: .main, compatibleWith: traits) ?? .clear
                }
            }
        }
        let heads = shapes.compactMap { shape -> FlowerHead? in
            guard let bot = shape.bot, let x = shape.x, let y = shape.y, let size = shape.size else { return nil }
            return FlowerHead(
                bot: bot, x: placing.x + x * placing.scale, y: placing.y + y * placing.scale,
                size: size * placing.scale)
        }
        let painted = Painted(image: image, height: height, heads: heads)
        made.setObject(Made(painted), forKey: key)
        return painted
    }

    private func read() -> [String: SceneDrawing] {
        if let drawings { return drawings }
        let file = Bundle.main.url(forResource: "scenes", withExtension: "json")
        let read = file.flatMap { try? Data(contentsOf: $0) }
            .flatMap { try? JSONDecoder().decode([String: SceneDrawing].self, from: $0) }
        drawings = read
        return read ?? [:]
    }

    private nonisolated func paint(
        _ shape: SceneShape, in context: CGContext, photo: UIImage?, ink: (String) -> UIColor
    ) {
        if let frame = shape.photo, frame.count == 2, let photo {
            context.saveGState()
            let place = CGRect(x: 0, y: 0, width: frame[0], height: frame[1])
            context.clip(to: place)
            let grown = max(place.width / photo.size.width, place.height / photo.size.height)
            let size = CGSize(width: photo.size.width * grown, height: photo.size.height * grown)
            photo.draw(
                in: CGRect(
                    x: (place.width - size.width) / 2, y: (place.height - size.height) / 2, width: size.width,
                    height: size.height))
            context.restoreGState()
            return
        }
        guard let data = shape.d else { return }
        context.saveGState()
        defer { context.restoreGState() }
        if let t = shape.t, t.count == 3 {
            context.translateBy(x: t[1], y: t[2])
            context.scaleBy(x: t[0], y: t[0])
        }
        context.addPath(traced(data).cgPath)
        if let shade = shape.shade {
            context.clip()
            let stops = shade.map { ($0.at, ink($0.c).withAlphaComponent($0.a)) }
            fade(context, stops, from: shape.from ?? 0, to: shape.to ?? 0)
            return
        }
        guard let written = shape.c else { return }
        var color = ink(written)
        if let a = shape.a { color = color.withAlphaComponent(a) }
        if let width = shape.stroke {
            context.setStrokeColor(color.cgColor)
            context.setLineWidth(width)
            context.strokePath()
        } else {
            context.setFillColor(color.cgColor)
            context.fillPath()
        }
    }

    /// One colour into the next from top to bottom.
    private nonisolated func fade(
        _ context: CGContext, _ stops: [(at: Double, color: UIColor)], from: Double, to: Double
    ) {
        let colors = stops.map(\.color.cgColor) as CFArray
        let places = stops.map { CGFloat($0.at) }
        guard
            let gradient = CGGradient(
                colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: colors, locations: places)
        else { return }
        context.drawLinearGradient(
            gradient, start: CGPoint(x: 0, y: from), end: CGPoint(x: 0, y: to),
            options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }
}

extension UIColor {
    convenience init(_ paint: Paint) {
        self.init(red: paint.red, green: paint.green, blue: paint.blue, alpha: paint.alpha)
    }
}
