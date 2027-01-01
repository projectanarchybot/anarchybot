import SwiftUI
import UIKit
import UserNotifications

private final class Delegate: NSObject, UIApplicationDelegate {
    func application(
        _: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        return true
    }
}

/// On the main thread, where the system wants to be told that the touch was dealt with.
extension Delegate: @preconcurrency UNUserNotificationCenterDelegate {
    func userNotificationCenter(
        _: UNUserNotificationCenter, didReceive response: UNNotificationResponse
    ) async {
        let conversationId = response.notification.request.identifier
        let approvalId = response.notification.request.content.userInfo[Notices.approvalKey] as? String
        await Notices.touched(conversationId, action: response.actionIdentifier, approvalId: approvalId)
    }
}

@main
struct AnarchyApp: App {
    @UIApplicationDelegateAdaptor private var delegate: Delegate
    @Environment(\.scenePhase) var phase

    var body: some Scene {
        WindowGroup {
            Root(graph: Graph.shared)
                .onOpenURL { Graph.shared.go($0) }
                .onChange(of: phase, initial: true) {
                    switch phase {
                    case .active: Graph.shared.appeared()
                    case .background: Graph.shared.left()
                    default: break
                    }
                }
        }
        .backgroundTask(.appRefresh(Notices.look)) { await Graph.shared.look() }
    }
}
