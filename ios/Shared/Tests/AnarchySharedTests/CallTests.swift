// What the server tells of a call, what the app makes of it and which sentence sounds.
import Foundation
import Testing

@testable import AnarchyShared

private func news(_ kind: String, _ number: Int = 0, _ text: String = "") -> CallNews {
    CallNews(callId: "c", news: kind, number: number, text: text)
}

private func talk(_ all: CallNews...) -> Talk {
    var talk = Talk()
    for one in all { talk.take(one) }
    return talk
}

@Test func theSubtitleFollowsWhatSounds() {
    var said = talk(news("sentence", 1, "Um."), news("sentence", 2, "Dois."))
    said.playing = 1

    #expect(said.current?.text == "Um.")
    #expect(said.next?.text == "Dois.")
}

@Test func aBotThatIsCutKeepsOnlyWhatItWasSaying() {
    var said = talk(news("sentence", 1, "Um."), news("sentence", 2, "Dois."))
    said.playing = 1
    var fallen = said
    said.take(news("hush"))
    fallen.fall()

    #expect(said.sentences.map(\.number) == [1])
    #expect(fallen.state == "onHold")
    #expect(fallen.next == nil)
}

@Test func speakingToAMutedMicrophoneIsToldOnce() {
    var said = Talk()
    said.mute()
    for _ in 0..<5 { said.took(0.5) }
    #expect(!said.unheard)

    said.took(0.5)

    #expect(said.unheard)
    said.mute()
    #expect(!said.unheard)
}

@Test func aQuietPieceStartsTheCountAgain() {
    var said = Talk()
    said.mute()
    for _ in 0..<5 { said.took(0.5) }
    said.took(0.01)
    said.took(0.5)

    #expect(!said.unheard)
}

@Test func theCallsOfThePersonAreRead() throws {
    let frame = decodeFrame(
        Data(#"{"type":"phone","phone":{"ringing":{"id":"r","agentId":"a","conversationId":"c"}}}"#.utf8))
    let said = decodeFrame(Data(#"{"type":"call","callId":"k","news":"sentence","number":2,"text":"Oi."}"#.utf8))

    #expect(frame == .phone(Phone(ringing: Ringing(id: "r", agentId: "a", conversationId: "c"))))
    #expect(said == .call(CallNews(callId: "k", news: "sentence", number: 2, text: "Oi.")))
}

@Test func aCallIsAskedForInTheLanguageOfTheAppAsAPhone() {
    let sent = Command.callStart("c", language: "pt-BR").frame(1)

    #expect(sent == #"{"conversationId":"c","language":"pt","phone":true,"request":1,"type":"callStart"}"#)
}

@Test func aSentenceIsToldAsItSoundsAndAgainWhenAllPlayed() {
    var playing = Playing()
    playing.mark(1)
    #expect(playing.take(0.2) == .init(sentence: 1, done: false))
    playing.mark(2)
    #expect(playing.take(0.5) == nil)
    #expect(playing.level == 0.2)

    #expect(playing.played(after: playing.cut) == .init(sentence: 2, done: false))
    #expect(playing.played(after: playing.cut) == .init(sentence: 2, done: true))
    #expect(playing.level == 0)
}

@Test func whatWasCutIsNotCountedAsPlayed() {
    var playing = Playing()
    playing.mark(1)
    _ = playing.take(0.2)
    let before = playing.cut
    playing.hush()
    playing.mark(2)
    _ = playing.take(0.2)

    #expect(playing.played(after: before) == nil)
    #expect(playing.played(after: playing.cut) == .init(sentence: 2, done: true))
}

@Test func theSoundGoesInPiecesOfOneSize() {
    var pieces = Pieces(of: 4)

    #expect(pieces.add(Data([1, 2, 3])) == [])
    #expect(pieces.add(Data([4, 5, 6, 7, 8, 9])) == [Data([1, 2, 3, 4]), Data([5, 6, 7, 8])])
    #expect(pieces.add(Data([10, 11, 12])) == [Data([9, 10, 11, 12])])
    #expect(loudness(Data(count: 4)) == 0)
    #expect(loudness(Data([0xff, 0x7f, 0xff, 0x7f])) == 1)
}
