// Starting, telling and ending the work the system shows out of the app.
import ActivityKit
import AnarchyShared
import Foundation

/// After this long in the background without news, what is shown says since when.
private let trusted: TimeInterval = 60

/// Where the team and the app stand when the system is told of the work.
struct Telling: Sendable {
    var goings: [Going]
    var server: String
    var person: String
    var language: String
    var online: Bool
    var visible: Bool
}

/// Only an app in front may begin one; out of it, what was begun is kept up to date.
func tellSystem(_ telling: Telling) async {
    let stale: Date? =
        !telling.online ? Date() : telling.visible ? nil : Date().addingTimeInterval(trusted)
    var told: Set<String> = []
    for activity in ActivityKit.Activity<Work>.activities {
        let conversation = activity.attributes.conversation
        let going = telling.goings.first { $0.conversation == conversation }
        let same = activity.attributes.server == telling.server && activity.attributes.person == telling.person
        if let going, same {
            told.insert(conversation)
            if activity.content.state != going || activity.content.staleDate != stale {
                await activity.update(ActivityContent(state: going, staleDate: stale))
            }
        } else if telling.online || !same {
            // Without news nothing is known to have ended: what shows stays.
            await activity.end(nil, dismissalPolicy: .immediate)
        }
    }
    guard telling.online, telling.visible, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
    for going in telling.goings where !told.contains(going.conversation) {
        let work = Work(
            conversation: going.conversation, server: telling.server, person: telling.person,
            language: telling.language)
        _ = try? Activity.request(attributes: work, content: ActivityContent(state: going, staleDate: stale))
    }
}

/// Leaving the server takes all of it away.
func endWork() async {
    for activity in ActivityKit.Activity<Work>.activities { await activity.end(nil, dismissalPolicy: .immediate) }
}

/// The conversations whose work is already shown.
func followedWork() -> Set<String> {
    Set(ActivityKit.Activity<Work>.activities.map(\.attributes.conversation))
}
