import { describe, expect, it } from 'vitest'
import type { MailAwaited, MailDraft, MailHead } from '../lib/protocol'
import { addressOf, groupMail, nameOf } from './groups'

const head = (id: string, more: Partial<MailHead> = {}): MailHead => ({
  id,
  accountId: 'a',
  account: 'A',
  from: { name: id, address: `${id}@exemplo.com` },
  subject: 'Assunto',
  at: 0,
  seen: false,
  newsletter: false,
  unsubscribe: false,
  starred: false,
  ...more,
})

const draft = (more: Partial<MailDraft>): MailDraft => ({
  id: 'd',
  accountId: 'a',
  to: ['Ana <ana@exemplo.com>'],
  cc: [],
  bcc: [],
  subject: 'Re: Assunto',
  text: 'Sim',
  changedAt: 1,
  signed: true,
  everyone: [],
  files: [],
  ...more,
})

const awaited: MailAwaited = { accountId: 'b', messageId: 'm', recipient: 'ze@exemplo.com', subject: 'Orçamento', sentAt: 0, chaseAt: 1 }

const promo = head('loja', { newsletter: true, unsubscribe: true })

describe('groupMail', () => {
  it('moves what has a reply ready out of what arrived', () => {
    const groups = groupMail([head('ana'), head('bia')], [draft({ answers: 'ana' })], [])
    expect(groups.ready.map((one) => one.answered?.id)).toEqual(['ana'])
    expect(groups.arrived.map((one) => one.id)).toEqual(['bia'])
  })

  it('stops showing as waiting what is already being chased', () => {
    expect(groupMail([], [], [awaited]).waiting).toHaveLength(1)
    expect(groupMail([], [draft({ inReplyTo: 'm' })], [awaited]).waiting).toHaveLength(0)
  })

  it('folds the newsletters never opened, unless something is looked for', () => {
    expect(groupMail([promo], [], []).newsletters).toHaveLength(1)
    expect(groupMail([promo], [], [], { search: 'LOJA' }).arrived).toHaveLength(1)
  })

  it('shows only the account chosen', () => {
    const groups = groupMail([head('ana')], [draft({})], [awaited], { account: 'b' })
    expect([groups.ready.length, groups.waiting.length, groups.arrived.length]).toEqual([0, 1, 0])
  })
})

describe('names of addresses', () => {
  it('reads both ways of writing one', () => {
    expect([nameOf('Ana <ana@exemplo.com>'), addressOf('Ana <ana@exemplo.com>')]).toEqual(['Ana', 'ana@exemplo.com'])
    expect([nameOf('ana@exemplo.com'), addressOf(' ana@exemplo.com ')]).toEqual(['ana@exemplo.com', 'ana@exemplo.com'])
  })
})
