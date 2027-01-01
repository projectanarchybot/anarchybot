// The scenes of the background: which one is on, what of it is drawn, where, and the colours read over it. Their
// shapes are those of the web, which native/scenes.mjs takes from it, and the rules are those of web/src/scene.
import Foundation

private let firstHourOfDay = 6
private let firstHourOfNight = 18
/// A thing smaller than this across and down is a star, which the name may cross.
private let star = 8.0
/// How many points of each line and curve are looked at.
private let samples = 16

/// A colour, each part from 0 to 1.
public struct Paint: Sendable, Equatable {
    public var red: Double
    public var green: Double
    public var blue: Double
    public var alpha = 1.0

    public init(red: Double, green: Double, blue: Double, alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    public init(_ rgb: UInt32) {
        red = Double((rgb >> 16) & 0xFF) / 255
        green = Double((rgb >> 8) & 0xFF) / 255
        blue = Double(rgb & 0xFF) / 255
    }

    /// `#rrggbb`, or `#rrggbbaa`; nothing when it is neither.
    public init?(written: String) {
        let digits = written.dropFirst()
        guard written.hasPrefix("#"), digits.count == 6 || digits.count == 8, let value = UInt32(digits, radix: 16)
        else { return nil }
        self.init(digits.count == 6 ? value : value >> 8)
        if digits.count == 8 { alpha = Double(value & 0xFF) / 255 }
    }

    /// Between this and `other` as a screen mixes them, part by part.
    public func mixed(_ other: Paint, _ share: Double) -> Paint {
        Paint(
            red: red + (other.red - red) * share, green: green + (other.green - green) * share,
            blue: blue + (other.blue - blue) * share)
    }

    /// How light it is, as the reading of one colour over another counts it.
    private var lightness: Double {
        func linear(_ share: Double) -> Double {
            share <= 0.04045 ? share / 12.92 : pow((share + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    public func contrast(_ other: Paint) -> Double {
        let (one, two) = (lightness, other.lightness)
        return (max(one, two) + 0.05) / (min(one, two) + 0.05)
    }
}

/// How a scene looks, by day or by night.
public struct SceneLook: Sendable {
    public var skyTop: UInt32
    public var skyFoot: UInt32
    /// The colour of the menu, which is that of the ground of the scene, and what it shades to near its foot.
    public var menu: UInt32
    public var end: UInt32
    /// The menu is light, and what is written on it dark.
    public var light: Bool
    /// The colour of what is written over the sky.
    public var ink: UInt32

    public init(_ skyTop: UInt32, _ skyFoot: UInt32, menu: UInt32, end: UInt32, light: Bool, ink: UInt32) {
        self.skyTop = skyTop
        self.skyFoot = skyFoot
        self.menu = menu
        self.end = end
        self.light = light
        self.ink = ink
    }
}

/// The size a scene is drawn in, and whether its sky is painted.
public struct SceneFrame: Sendable {
    public var width: Double
    public var height: Double
    public var sky: Bool

    public init(width: Double, height: Double, sky: Bool) {
        self.width = width
        self.height = height
        self.sky = sky
    }
}

/// By the clock of the device, from six to six, or else by the theme.
public func isNight(byHour: Bool, dark: Bool, hour: Int) -> Bool {
    byHour ? hour < firstHourOfDay || hour >= firstHourOfNight : dark
}

/// The scene chosen, or each day the next of the list, where a photo takes part only when there is one.
public func sceneOf(_ choice: Background, day: Int) -> String {
    let all = sceneLooks.pairs.map(\.key)
    guard choice.daily else { return all.contains(choice.scene) ? choice.scene : all[0] }
    let there = all.filter { $0 != "photo" || choice.photo != nil }
    return there[(day % there.count + there.count) % there.count]
}

/// The colour of the menu over a photo, as web/src/scene/photo.ts works it out: the middle of its points,
/// darkened until what is written quietest there reads even with white behind the glass of the menu.
public func menuColor(of points: [UInt32]) -> String {
    let all = points.map { Paint($0) }
    let count = Double(max(all.count, 1))
    var color = Paint(
        red: all.reduce(0) { $0 + $1.red } / count, green: all.reduce(0) { $0 + $1.green } / count,
        blue: all.reduce(0) { $0 + $1.blue } / count)
    let quiet = Paint(PhotoLimits.quiet)
    while quiet.contrast(color.mixed(Paint(0xFFFFFF), PhotoLimits.through)) < 4.5 {
        color = color.mixed(Paint(0), 0.1)
    }
    let parts = [color.red, color.green, color.blue].map { Int($0 * 255) }
    return "#" + parts.map { ($0 < 16 ? "0" : "") + String($0, radix: 16) }.joined()
}

/// A colour of a fading: its place, and how solid it is.
public struct SceneStop: Decodable, Sendable {
    public var at: Double
    public var c: String
    public var a: Double
}

/// One thing of a scene: a path, the head of the bot of a flower, or the photo of the person.
public struct SceneShape: Decodable, Sendable {
    public var d: String?
    /// `#rrggbb`, the name of a colour of the design system, or `photo`, that of the menu over the photo.
    public var c: String?
    /// A fading from `from` to `to`.
    public var shade: [SceneStop]?
    public var from: Double?
    public var to: Double?
    public var a: Double?
    public var stroke: Double?
    /// How many times as big, then how far across and down.
    public var t: [Double]?
    public var bot: Int?
    public var x: Double?
    public var y: Double?
    public var size: Double?
    /// Which flower of the garden this is part of: there are only as many as there are bots.
    public var flower: Int?
    public var photo: [Double]?
}

private typealias Frames = [String: [String: [SceneShape]]]

public struct SceneDrawing: Decodable, Sendable {
    private let shapes: [String: [String: [SceneShape]]]
    /// The garden of who has no bot: flowers without a face.
    private let bare: [String: [String: [SceneShape]]]?
    /// The photo, once there is one.
    private let given: [String: [String: [SceneShape]]]?

    /// What is drawn of it in a frame, by what there is to show.
    public func drawn(night: Bool, frame: String, bots: Int, photo: Bool) -> [SceneShape] {
        let frames: Frames = (photo ? given : nil) ?? (bots == 0 ? bare : nil) ?? shapes
        let all = frames[night ? "night" : "day"]?[frame] ?? []
        return all.filter { shape in shape.flower.map { bots == 0 || $0 < bots } ?? true }
    }
}

/// The points along the edge of a thing, where it is drawn in its frame.
private func edge(of shape: SceneShape) -> [Point] {
    if let x = shape.x, let y = shape.y, let size = shape.size {
        return [Point(x, y), Point(x + size, y + size)]
    }
    guard let path = shape.d, let strokes = strokes(of: path) else { return [] }
    var points: [Point] = []
    var at = Point(0, 0)
    func along(_ to: Point, _ point: (Double) -> Point) {
        points += (0...samples).map { point(Double($0) / Double(samples)) }
        at = to
    }
    func between(_ one: Point, _ two: Point, _ t: Double) -> Point {
        Point(one.x + (two.x - one.x) * t, one.y + (two.y - one.y) * t)
    }
    for stroke in strokes {
        let from = at
        switch stroke {
        case .move(let to):
            at = to
        case .line(let to):
            along(to) { between(from, to, $0) }
        case .quad(let control, let to):
            along(to) { t in between(between(from, control, t), between(control, to, t), t) }
        case .curve(let first, let second, let to):
            along(to) { t in
                let middle = between(first, second, t)
                let before = between(between(from, first, t), middle, t)
                return between(before, between(middle, between(second, to, t), t), t)
            }
        case .close:
            break
        }
    }
    guard let t = shape.t, t.count == 3 else { return points }
    return points.map { Point(t[1] + t[0] * $0.x, t[2] + t[0] * $0.y) }
}

/// How high above the bottom of its frame the things of a scene reach between two places across.
public func rise(of shapes: [SceneShape], in frame: SceneFrame, from: Double, to: Double) -> Double {
    var highest = frame.height
    for shape in shapes {
        let points = edge(of: shape)
        let across = points.map(\.x)
        let down = points.map(\.y)
        guard let left = across.min(), let right = across.max(), let top = down.min(), let foot = down.max(),
            right - left >= star || foot - top >= star
        else { continue }
        for point in points where point.x >= from && point.x <= to {
            highest = min(highest, point.y)
        }
    }
    return frame.height - highest
}

/// Where a frame goes in the place it is drawn: how many times as big, and its corner.
public struct Placing: Sendable, Equatable {
    public var scale: Double
    public var x: Double
    public var y: Double

    public init(scale: Double, x: Double, y: Double) {
        self.scale = scale
        self.x = x
        self.y = y
    }
}

/// On the bottom and in the middle. With a sky that goes on up it is as wide as the place, and nothing of it
/// is cut at the sides however tall the place is; or else it fills the place, as the web does.
public func place(_ frame: SceneFrame, width: Double, height: Double, goesUp: Bool) -> Placing {
    let across = width / frame.width
    let scale = goesUp ? across : max(across, height / frame.height)
    return Placing(scale: scale, x: (width - frame.width * scale) / 2, y: height - frame.height * scale)
}
