// The chats a person is told by, and what they write about themselves.
import Foundation
import Testing

@testable import AnarchyShared

// It catches a chat that waits for a tap and shows no numbers, and a link of one touch that is lost.
@Test func theStateOfAChatIsRead() throws {
    let none = #"{"requests":false,"answers":false,"routines":false,"limit":false,"reminders":false}"#
    let kinds = ["push", "telegram", "whatsapp", "slack", "discord"].map { "\"\($0)\":\(none)" }
    let sent =
        "{\(kinds.joined(separator: ",")),"
        + #""link":{"phone":{"open":"https://t.me/x"}},"#
        + #""slackBot":{"name":"Lia","tied":false,"open":"https://x","wait":{"numbers":[1,2,3]}},"#
        + #""number":{"number":"+55 11 9","tied":false,"code":"A B","setup":{"state":"failed","problem":"key"}}}"#
    let notices = try JSONDecoder().decode(ServerNotices.self, from: Data(sent.utf8))
    #expect(notices.link?.phone?.open == "https://t.me/x")
    #expect(notices.chat(of: "slack")?.wait?.numbers == [1, 2, 3])
    #expect(notices.number?.setup?.problem == "key")
    #expect(whatsappOpens(number: "+55 11 9", code: "A B") == "https://wa.me/55119?text=A%20B")
}

// It catches a photo taken away by saving the name, and a colour lost for not being sent.
@Test func whatThePersonWritesIsSent() {
    let kept = Command.setMe(NewMe(name: "Marina", callsMe: "", color: "blue", hidesReading: false))
    #expect(kept.fields["color"] == .text("blue"))
    #expect(kept.fields["photo"] == nil && kept.fields["dropPhoto"] == .flag(false))
    let sent = Command.setMe(
        NewMe(name: "", callsMe: "Má", color: nil, photo: Data([1]), hidesReading: true))
    #expect(sent.fields["color"] == nil && sent.fields["photo"] == .text("AQ=="))
    #expect(sent.fields["hidesReading"] == .flag(true))
}

// It catches the language sent as the system names it ("pt-BR"), which the server refuses.
@Test func theLanguageSentIsOneTheServerKnows() {
    #expect(Command.testNotices(language: "pt-BR").fields["language"] == .text("pt"))
    #expect(Command.linkTelegram(language: "en-US").fields["language"] == .text("en"))
}
