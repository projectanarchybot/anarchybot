// The meeting of a group, marked and had by voice until its record, and what a call keeps in its conversation
// and asks for when the camera is pressed, with their pictures.
import AnarchyShared
import XCTest

private let groupOpening = "echo reunião da casa"
/// The imitated bot does what the topic says, as one would note what was agreed.
private let noting = #"tool meeting_note {"kind":"task","text":"Pedir café"}"#
/// The imitated bot stays in this turn until it is taken from it, and the meeting waits there.
private let waiting = "wait"

extension FlowsTests {
    func testHTheMeetingAndTheCall() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try turningTheVoiceOn(port: port, code: code)
        let (other, group) = try aGroup(port: port, code: code)
        try startIn(port, code)
        try marked(other, group)
        try byVoice()
        try finished { await other.stop() }
        try theCallKeptAndTheCamera()
        inOtherLooks { look in
            tap(tab("conversas"))
            tap(contact(groupOpening))
            seen(element("record"))
            picture("reuniao-registro\(look)")
            tap(element("startMeeting"))
            seen(element("topic"))
            picture("reuniao-marcar\(look)")
            XCTAssertNoThrow(try everythingIsNamed(on: "reuniao-marcar"))
        }
        XCTAssertEqual(nameless, [])
    }

    /// Another device of the person makes a group of two bots.
    private func aGroup(port: UInt16, code: String) throws -> (Session, String) {
        let (other, _) = try another(port: port, code: code)
        let group = newId()
        try finished {
            _ = await other.addBot(name: "Bia", does: "Cuida das contas", shape: "leaf", color: "violet")
            for await state in await other.states() {
                let both = state.bots.filter { $0.name == "Nina" || $0.name == "Bia" }
                if both.count < 2 { continue }
                await other.create(both.map(\.id), groupOpening, conversationId: group)
                await other.open(group)
                break
            }
        }
        return (other, group)
    }

    private func marked(_ other: Session, _ group: String) throws {
        tap(tab("conversas"))
        tap(contact(groupOpening))
        tap(element("startMeeting"))
        seen(element("topic"))
        picture("reuniao-marcar")
        try everythingIsNamed()
        try finished {
            for await state in await other.states() {
                guard let meeting = state.conversations[group]?.meetings.first(where: { $0.state == "planned" })
                else { continue }
                var edit = meeting.edit
                edit.topics.append(TopicEdit(id: nil, title: noting, agentId: meeting.chair, minutes: 3))
                _ = await other.refusal(.meetingSave(meeting.id, edit))
                break
            }
        }
        seen(app.buttons.matching(NSPredicate(format: "label CONTAINS 'meeting_note'")).firstMatch)
        tap(element("addTopic"))
        write(waiting, in: "topicName")
        picture("reuniao-assunto")
        try everythingIsNamed(underASheet: true)
        tap(element("saveTopic"))
        gone(element("saveTopic"))
    }

    private func byVoice() throws {
        tap(element("begin"))
        seen(element("round"))
        // Reached once the turns before it are done.
        let now = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH %@", "\(waiting), ")).firstMatch
        XCTAssertTrue(now.waitForExistence(timeout: 3 * patience), "never the turn that waits")
        picture("reuniao-voz")
        try everythingIsNamed()
        tap(element("seeAgenda"))
        seen(element("meetingSide"))
        picture("reuniao-pauta")
        tap(element("seeAgenda"))
        tap(element("hangUp"))
        XCTAssertTrue(element("record").waitForExistence(timeout: 3 * patience), "no record of the meeting")
        gone(element("hangUp"))
        picture("reuniao-registro")
        tap(element("putOnBoard"))
        gone(element("putOnBoard"))
    }

    private func theCallKeptAndTheCamera() throws {
        back()
        tap(contact("Nina"))
        call()
        tap(element("camera"))
        // A simulator has no camera: what can be walked is saying no to it.
        let no = system.buttons.matching(NSPredicate(format: "label IN %@", ["Don’t Allow", "Don't Allow"])).firstMatch
        if no.waitForExistence(timeout: 10) {
            no.tap()
            seen(text(said.call_noCamera))
            picture("ligacao-sem-camera")
            try everythingIsNamed()
            tap(button(said.call_ok))
        }
        hangUp()
        seen(element("callCard"))
        picture("ligacao-cartao")
        back()
    }
}
