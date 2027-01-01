// The background of the menu as the screens show it: the scene of the moment, its colours over what is written,
// its picture and the photo of the person.
import AnarchyShared
import SwiftUI
import UIKit

/// The width from which the scene has frames of its own, with things of the same size.
private let wideFrom = 600.0

/// What is on now. Nothing where there is no background.
struct Backdrop {
    var way: String
    var scene: String
    var night: Bool
    var look: SceneLook
    /// The photo, when it is the scene.
    var photo: KeptPhoto?

    init?(_ choice: Background?, dark: Bool, at date: Date = Date()) {
        guard let choice, !choice.plain else { return nil }
        let local = date.timeIntervalSince1970 + Double(TimeZone.current.secondsFromGMT(for: date))
        scene = sceneOf(choice, day: Int((local / 86_400).rounded(.down)))
        night = isNight(byHour: choice.hour, dark: dark, hour: Calendar.current.component(.hour, from: date))
        guard let look = sceneLooks[scene]?[night ? 1 : 0] else { return nil }
        self.look = look
        way = choice.way
        photo = scene == "photo" ? choice.photo : nil
    }

    var menu: Color {
        photo.flatMap { Paint(written: $0.color) }.map { Color($0) } ?? Color(hex: look.menu)
    }

    var end: Color { photo == nil ? Color(hex: look.end) : menu }
    var ink: Color { Color(hex: look.ink) }
    var tones: Tones { Tones(look.light ? lightMenuTones : darkMenuTones) }
    /// The clock of the system over the menu, and over the sky.
    var menuBar: UIStatusBarStyle { look.light ? .darkContent : .lightContent }
    var skyBar: UIStatusBarStyle { Paint(look.ink).contrast(Paint(0)) < 4.5 ? .darkContent : .lightContent }

    /// The name of a frame for this width.
    func frame(_ name: String, width: Double) -> String {
        width < wideFrom ? name : "wide" + name.prefix(1).uppercased() + name.dropFirst()
    }
}

/// The colours of what is written over a menu: those of the theme, or those a background asks.
struct Tones {
    var ink = Tint.ink
    var muted = Tint.muted
    var field = Tint.field
    var panel = Tint.panel
    var line = Tint.line
    var greenInk = Tint.greenInk
    /// Over a background, what is not chosen is seen through.
    var over = false

    init() {}

    init(_ written: [String: String]) {
        func color(_ name: String) -> Color {
            written[name].flatMap { Paint(written: $0) }.map { Color($0) } ?? .clear
        }
        ink = color("ink")
        muted = color("muted")
        field = color("field")
        panel = color("panel")
        line = color("line")
        greenInk = color("green-ink")
        over = true
    }
}

extension EnvironmentValues {
    @Entry var tones = Tones()
}

extension Color {
    init(_ paint: Paint) {
        self.init(.sRGB, red: paint.red, green: paint.green, blue: paint.blue, opacity: paint.alpha)
    }
}

/// The colour of the menu, which shades to a second one near its foot where the scene calls for it, as the web.
struct MenuGround: View {
    let backdrop: Backdrop?

    var body: some View {
        if let backdrop {
            LinearGradient(
                stops: [
                    .init(color: backdrop.menu, location: 0.5), .init(color: backdrop.end, location: 0.88),
                    .init(color: backdrop.menu, location: 0.95),
                ], startPoint: .top, endPoint: .bottom)
        } else {
            Tint.window
        }
    }
}

/// A scene as wide as its place. Until it is drawn there is only its sky.
struct SceneView: View {
    @Environment(\.displayScale) var pixels
    @Environment(\.colorScheme) var scheme
    let backdrop: Backdrop
    let frame: String
    let width: Double
    let height: Double
    var goesUp = false
    var clear = CGSize.zero
    /// The team whose bots are the flowers of the garden.
    var team: TeamState
    /// The photo of the person, once it is here.
    var photo: UIImage?
    @State var painted: Painted?

    var body: some View {
        let bots = Array(team.bots.prefix(5))
        let asked = ScenePicture(
            scene: backdrop.scene, night: backdrop.night, frame: frame, width: width, height: height,
            goesUp: goesUp && photo == nil, down: clear.height, across: clear.width, pixels: pixels, bots: bots.count,
            dark: scheme == .dark,
            photo: photo == nil ? nil : backdrop.photo?.taken, tint: backdrop.photo?.color ?? "")
        let tall = painted?.height ?? height
        ZStack(alignment: .topLeading) {
            if sceneFrames[frame]?.sky == true {
                LinearGradient(
                    colors: [Color(hex: backdrop.look.skyTop), Color(hex: backdrop.look.skyFoot)], startPoint: .top,
                    endPoint: .bottom)
            }
            if let painted {
                Image(uiImage: painted.image)
                ForEach(painted.heads) { head in
                    if bots.indices.contains(head.bot) {
                        let bot = bots[head.bot]
                        BotFace(
                            shape: bot.shape, tone: tone(bot.color), size: head.size,
                            state: team.stateOf(bot.id, now: now()), still: true
                        )
                        .offset(x: head.x, y: head.y)
                    }
                }
            }
        }
        .frame(width: width, height: tall, alignment: .topLeading)
        .clipped()
        .accessibilityHidden(true)
        .task(id: asked) { painted = await SceneArtist.shared.paint(asked, photo: photo) }
    }
}

/// The photo of the background on this device, named by when it was kept.
enum BackgroundPhotos {
    static let folder = URL.cachesDirectory.appending(path: "background", directoryHint: .isDirectory)

    /// Leaving the server takes its photo along.
    static func forget() {
        try? FileManager.default.removeItem(at: folder)
    }
}

extension Graph {
    /// The photo of the background, brought from the server the first time.
    func backgroundPhoto(_ taken: Int64?) async -> UIImage? {
        guard let taken else { return nil }
        let file = BackgroundPhotos.folder.appending(path: "\(taken).webp")
        if let kept = UIImage(contentsOfFile: file.path) { return kept }
        guard let session else { return nil }
        try? FileManager.default.createDirectory(at: BackgroundPhotos.folder, withIntermediateDirectories: true)
        guard await session.download("/background?taken=\(taken)", into: file) else { return nil }
        return UIImage(contentsOfFile: file.path)
    }
}
