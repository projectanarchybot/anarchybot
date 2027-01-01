// The background a person chose for their menu, as web/src/lib/protocol.ts says it.
import Foundation

/// The colour of the menu over the photo, and when it was kept, which names it.
public struct KeptPhoto: Codable, Sendable, Equatable {
    public var color: String
    public var taken: Int64

    public init(color: String, taken: Int64) {
        self.color = color
        self.taken = taken
    }
}

public struct Background: Codable, Sendable, Equatable {
    /// `top`, `menu` or `home`: where the scene shows.
    public var way = SceneStart.way
    public var scene = SceneStart.scene
    /// Day and night by the clock of the device, instead of by the theme.
    public var hour = SceneStart.hour
    /// The next scene each day.
    public var daily = SceneStart.daily
    /// No background: the menu is plain.
    public var plain = SceneStart.plain
    public var photo: KeptPhoto?

    public init() {}

    private enum CodingKeys: String, CodingKey {
        case way, scene, hour, daily, plain, photo
    }

    /// What the server leaves out is what the person has before choosing.
    public init(from decoder: any Decoder) throws {
        let told = try decoder.container(keyedBy: CodingKeys.self)
        way = try told.decodeIfPresent(String.self, forKey: .way) ?? way
        scene = try told.decodeIfPresent(String.self, forKey: .scene) ?? scene
        hour = try told.decodeIfPresent(Bool.self, forKey: .hour) ?? hour
        daily = try told.decodeIfPresent(Bool.self, forKey: .daily) ?? daily
        plain = try told.decodeIfPresent(Bool.self, forKey: .plain) ?? plain
        photo = try told.decodeIfPresent(KeptPhoto.self, forKey: .photo)
    }
}

let backgroundCommandsSent = ["setBackground", "removeBackgroundPhoto"]

extension Commands {
    static func setBackground(_ choice: Background) -> Command {
        Command(
            type: "setBackground",
            fields: [
                "way": .text(choice.way), "scene": .text(choice.scene), "hour": .flag(choice.hour),
                "daily": .flag(choice.daily), "plain": .flag(choice.plain),
            ])
    }

    static func removeBackgroundPhoto() -> Command {
        Command(type: "removeBackgroundPhoto", fields: [:])
    }
}
