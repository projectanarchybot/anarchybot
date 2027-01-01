// The site of the accounts and the door of a home, imitated in front of a real server, which is what is come
// into: the cookie given at the door is one the server itself gave for its code.
import Foundation
import os

let accountEmail = "marina@exemplo.com"
let accountPassword = "uma senha de teste"

/// What the site and the door say now, which each step of a walk changes.
struct Saying {
    var computers = 2
    /// Whether the person said in the e-mail that it is them.
    var mailed = false
    var refusing = false
    var signedOut = false
}

final class Service: Sendable {
    let saying = OSAllocatedUnfairLock(initialState: Saying())
    /// Where the app finds the site, and the computers of the account: the wall itself.
    let address: String
    private let cookie: String

    init(address: String, cookie: String) {
        self.address = address
        self.cookie = cookie
    }

    var answer: Answer {
        { [self] head, body in said(head, body) }
    }

    private func said(_ head: String, _ body: String) -> String? {
        let line = String(head.prefix { $0 != "\r" })
        let now = saying.withLock { $0 }
        if line.contains("/api/app/sign-in ") {
            return body.contains(accountPassword)
                ? json(200, #"{"token":"t"}"#) : json(403, #"{"error":"wrong"}"#)
        }
        if line.contains("/api/app/sign-out ") {
            saying.withLock { $0.signedOut = true }
            return json(200, "{}")
        }
        if line.contains("/api/app/computers ") {
            return head.contains("Authorization:") ? json(200, listed(now.computers)) : json(401, #"{"error":"ended"}"#)
        }
        if line.contains("/api/app/ticket ") { return json(200, #"{"ticket":"first"}"#) }
        if line.contains("/api/app/sure ") {
            return json(200, now.mailed ? #"{"ticket":"sure"}"# : #"{"waits":true}"#)
        }
        if line.hasPrefix("POST /enter ") { return body.contains("sure") ? inside() : atTheDoor("waiting") }
        if line.hasPrefix("GET /session ") && head.contains("-arrival-") {
            return atTheDoor(now.refusing ? "refused" : "waiting")
        }
        return nil
    }

    private func listed(_ count: Int) -> String {
        let home = #"{"id":1,"label":"Casa","address":"\#(address)","online":true}"#
        let shop = #"{"id":2,"label":"Loja","address":"\#(address)","online":false,"seenAt":0}"#
        return #"{"computers":[\#(count > 1 ? "\(home),\(shop)" : home)]}"#
    }

    private func json(_ status: Int, _ body: String, _ more: String = "") -> String {
        "HTTP/1.1 \(status) x\r\nContent-Type: application/json\r\n\(more)Content-Length: \(body.utf8.count)\r\n"
            + "Connection: close\r\n\r\n\(body)"
    }

    private func atTheDoor(_ arrival: String) -> String {
        json(
            401, #"{"arrival":"\#(arrival)","computer":"Casa","sure":"\#(address)/sure"}"#,
            "Set-Cookie: anarchy-arrival-casa=1\r\n")
    }

    private func inside() -> String {
        "HTTP/1.1 204 x\r\nSet-Cookie: \(cookie)\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    }
}
