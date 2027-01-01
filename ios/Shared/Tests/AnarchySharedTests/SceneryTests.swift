import Foundation
import Testing

@testable import AnarchyShared

// It catches a colour of the menu that what is written on it cannot be read over.
@Test func whatIsWrittenOnTheMenuReads() throws {
    for (scene, looks) in sceneLooks.pairs {
        for look in looks {
            let tones = look.light ? lightMenuTones : darkMenuTones
            let ink = try #require(Paint(written: tones["ink"] ?? ""))
            let muted = try #require(Paint(written: tones["muted"] ?? ""))
            for behind in [Paint(look.menu), Paint(look.end)] {
                #expect(ink.contrast(behind) >= 4.5, "\(scene)")
                #expect(muted.contrast(behind) >= 4.5, "\(scene)")
            }
        }
    }
}

// It catches the name at the top being lost in the sky. The sky of a photo is only seen until there is one.
@Test func theNameReadsOverTheSky() {
    for (scene, looks) in sceneLooks.pairs where scene != "photo" {
        for look in looks {
            for down in [0.25, 0.4, 0.5] {
                let sky = Paint(look.skyTop).mixed(Paint(look.skyFoot), down)
                #expect(Paint(look.ink).contrast(sky) >= 4.5, "\(scene) at \(down)")
            }
        }
    }
}

// It catches a photo leaving a menu too light for its words, as a white one would.
@Test func theMenuOverAPhotoIsDarkEnough() throws {
    let muted = try #require(Paint(written: darkMenuTones["muted"] ?? ""))
    for point: UInt32 in [0xFFFFFF, 0x000000, 0xFFE000, 0x80C0FF] {
        let menu = try #require(Paint(written: menuColor(of: Array(repeating: point, count: 1024))))
        // As much of white as the glass of the menu may have behind it.
        #expect(muted.contrast(menu.mixed(Paint(0xFFFFFF), 0.15)) >= 4.4, "\(point)")
    }
}

@Test func theNightIsByTheClockOrByTheTheme() {
    #expect(isNight(byHour: true, dark: false, hour: 5))
    #expect(!isNight(byHour: true, dark: true, hour: 6))
    #expect(isNight(byHour: true, dark: false, hour: 18))
    #expect(isNight(byHour: false, dark: true, hour: 12))
    #expect(!isNight(byHour: false, dark: false, hour: 0))
}

// It catches a day landing on the photo of who has none, or two days in a row on the same scene.
@Test func oneSceneADayAndAPhotoOnlyWhenThereIsOne() {
    var daily = Background()
    daily.daily = true
    var chosen = Background()
    chosen.scene = "sea"
    #expect(sceneOf(chosen, day: 3) == "sea")
    let without = (0..<30).map { sceneOf(daily, day: $0) }
    #expect(!without.contains("photo"))
    #expect(zip(without, without.dropFirst()).allSatisfy { $0 != $1 })
    daily.photo = KeptPhoto(color: "#112233", taken: 1)
    #expect((0..<30).map { sceneOf(daily, day: $0) }.contains("photo"))
}

// It catches a scene this app does not have yet leaving the menu without one.
@Test func aSceneUnknownHereIsTheFirst() {
    var chosen = Background()
    chosen.scene = "volcano"
    #expect(sceneOf(chosen, day: 0) == sceneLooks.pairs[0].key)
}

// It catches a background of an older server read as nothing, and what the server keeps not being heard.
@Test func theBackgroundIsReadAndWhatIsLeftOutIsTheStart() throws {
    let frame = Data(
        ##"{"type":"background","background":{"scene":"sea","photo":{"color":"#102030","taken":7}}}"##.utf8)
    var expected = Background()
    expected.scene = "sea"
    expected.photo = KeptPhoto(color: "#102030", taken: 7)
    #expect(decodeFrame(frame) == .background(expected))
}

// It catches a choice asked in other names than the server's.
@Test func theChoiceIsAskedByItsFiveFields() {
    var chosen = Background()
    chosen.way = "top"
    chosen.photo = KeptPhoto(color: "#102030", taken: 7)
    let command = Commands.setBackground(chosen)

    #expect(command.type == "setBackground")
    #expect(command.fields.keys.sorted() == ["daily", "hour", "plain", "scene", "way"])
    #expect(command.fields["way"] == .text("top"))
}

private let frame = SceneFrame(width: 390, height: 196, sky: true)
private func thing(_ path: String) -> SceneShape { SceneShape(d: path, c: "#ffffff") }

// It catches the name lying over the moon or a balloon: a thing behind it pushes the picture down.
@Test func aThingBehindTheNameCountsAndOneBesideItDoesNot() {
    let moon = thing("M40 80h40v40h-40Z")
    let far = thing("M300 20h40v40h-40Z")

    #expect(rise(of: [moon, far], in: frame, from: 0, to: 150) == 116)
    #expect(rise(of: [far], in: frame, from: 0, to: 150) == 0)
}

// It catches a star, which the name may cross, pushing the picture down as a moon would.
@Test func aStarDoesNotPushThePicture() {
    #expect(rise(of: [thing("M40 20h3v3h-3Z")], in: frame, from: 0, to: 150) == 0)
}

// It catches a shape measured without being moved and grown as it is drawn.
@Test func aThingIsMeasuredWhereItIsDrawn() {
    var cloud = thing("M0 0h20v10h-20Z")
    cloud.t = [2, 30, 60]

    #expect(rise(of: [cloud], in: frame, from: 0, to: 150) == 136)
}

// It catches a picture with sky cut at the sides when it has to be taller, and a band with an empty edge.
@Test func aSkyGoesOnUpAndTheRestFills() {
    let sky = place(frame, width: 390, height: 250, goesUp: true)
    #expect(sky == Placing(scale: 1, x: 0, y: 54))
    let filled = place(frame, width: 390, height: 250, goesUp: false)
    #expect(filled.scale == 250.0 / 196.0)
    #expect(abs(filled.y) < 0.001)
}

// It catches the scenes the app carries with a shape it cannot read, which would be left out without a word.
@Test func everyShapeOfEverySceneCanBeRead() throws {
    let file = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().appendingPathComponent("App/Generated/scenes.json")
    let drawings = try JSONDecoder().decode([String: SceneDrawing].self, from: Data(contentsOf: file))

    #expect(drawings.keys.sorted() == sceneLooks.pairs.map(\.key).sorted())
    for (scene, drawing) in drawings {
        for night in [false, true] {
            for name in sceneFrames.pairs.map(\.key) {
                let shapes = drawing.drawn(night: night, frame: name, bots: 2, photo: false)
                #expect(!shapes.isEmpty, "\(scene) \(name)")
                #expect(shapes.compactMap(\.d).allSatisfy { strokes(of: $0) != nil }, "\(scene) \(name)")
                #expect(shapes.allSatisfy { ($0.flower ?? 0) < 2 && ($0.bot ?? 0) < 2 }, "\(scene) \(name)")
            }
        }
    }
}

// It catches a menu without its scene on opening the app away from the network.
@Test @TeamActor func theBackgroundOfBeforeShowsWithoutNetwork() {
    let store = Memory()
    store.keep("background", #"{"scene":"sea","way":"top"}"#)
    let session = Session(
        door: Door(device: "test"), server: Server(origin: "https://casa.example", cookie: "c"), store: store,
        zone: "UTC")

    #expect(session.state.background?.scene == "sea")
    #expect(session.state.background?.way == "top")
}
