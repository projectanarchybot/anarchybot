import type { MailAwaited, MailDraft, MailHead } from '../lib/protocol'

/** A draft with the message it answers, when that is among the arrived. */
export type Ready = { draft: MailDraft; answered?: MailHead }

export type Groups = { ready: Ready[]; waiting: MailAwaited[]; arrived: MailHead[]; newsletters: MailHead[] }

/** After sending what answers nothing, the person is reminded when this many days pass without an answer. */
export const CHASE_DAYS = 5

const MAILBOX = /^\s*(.*?)\s*<([^<>]*)>\s*$/

/** The name in "Name <address>", or what was written when there is none. */
export const nameOf = (written: string): string => MAILBOX.exec(written)?.[1] || addressOf(written)

export const addressOf = (written: string): string => MAILBOX.exec(written)?.[2] ?? written.trim()

/** What needs no bot to be told apart: answers to approve, what was not answered, and what arrived. */
export function groupMail(
  inbox: MailHead[],
  drafts: MailDraft[],
  awaited: MailAwaited[],
  { account, search = '' }: { account?: string; search?: string } = {},
): Groups {
  const wanted = search.trim().toLocaleLowerCase()
  const found = (...words: (string | undefined)[]) => wanted === '' || words.some((one) => one?.toLocaleLowerCase().includes(wanted))
  const ofAccount = (one: { accountId: string }) => account === undefined || one.accountId === account

  const messages = new Map(inbox.map((one) => [one.id, one]))
  const answered = new Set(drafts.map((one) => one.answers))
  const chased = new Set(drafts.map((one) => one.inReplyTo))
  const here = inbox.filter((one) => ofAccount(one) && !answered.has(one.id) && found(one.from.name, one.from.address, one.subject))
  // While something is looked for, nothing stays folded away.
  const unread = (one: MailHead) => wanted === '' && !one.seen && one.newsletter && one.unsubscribe

  return {
    ready: drafts
      .map((draft) => ({ draft, answered: draft.answers === undefined ? undefined : messages.get(draft.answers) }))
      .filter(({ draft, answered }) => ofAccount(draft) && found(...draft.to, draft.subject, draft.text, answered?.from.name, answered?.subject)),
    waiting: awaited.filter((one) => ofAccount(one) && !chased.has(one.messageId) && found(one.name, one.recipient, one.subject)),
    arrived: here.filter((one) => !unread(one)),
    newsletters: here.filter(unread),
  }
}
