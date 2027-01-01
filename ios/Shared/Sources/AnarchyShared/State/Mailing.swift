// The drafts of e-mail, which go only when the person sends them.

extension Session {
    /// Keeps a draft, new when it has no id, and says what it was kept as or why it was not.
    public func keepDraft(_ draft: [String: Value]) async -> (MailDraft?, String?) {
        await told(.putMailDraft(draft), "mailDraft")
    }

    /// Writes a new draft and sends it, which is the yes of the person. The id is that of the draft once kept, so
    /// that a second try leaves no copy behind; `refused` is why it did not go.
    public func sendNewDraft(_ draft: [String: Value], chaseDays: Int?) async -> (id: String?, refused: String?) {
        let (kept, reason) = await keepDraft(draft)
        guard let kept else { return (nil, reason ?? "offline") }
        return (kept.id, await refusal(.sendMailDraft(kept.id, changedAt: kept.changedAt, chaseDays: chaseDays)))
    }

    /// Sends a draft as it is on the screen: what was typed over it is kept first. The result is why it did not
    /// go, or nothing when it did.
    public func sendDraft(_ draft: MailDraft, as text: String, chaseDays: Int?) async -> String? {
        var changedAt = draft.changedAt
        if text != draft.text {
            let (kept, reason) = await keepDraft(["id": .text(draft.id), "text": .text(text)])
            guard let kept else { return reason ?? "offline" }
            changedAt = kept.changedAt
        }
        return await refusal(.sendMailDraft(draft.id, changedAt: changedAt, chaseDays: chaseDays))
    }
}
