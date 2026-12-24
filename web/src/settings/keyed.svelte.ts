/** A service that is only looked at, while the person adds or changes it. */

import type { App } from '../lib/app.svelte'
import type { Connector, ReadyService, SettingsQuestion, TriedRead } from '../lib/protocol'
import { newId } from '../lib/route'
import { t } from '../lib/page-texts'

type Problem = NonNullable<TriedRead['problem']>
export type Read = { name: string; path: string; brings: string; on: boolean }

/** The server refuses the key whole, or only for this. */
const ofTheKey = (problem: Problem | undefined) => problem === 'refused' || problem === 'forbidden'

/** The name of its tool, out of what the person calls it: small letters, digits and `_`. */
function toolName(words: string, taken: string[]): string {
  const plain = words.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
  const base = plain.replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '').slice(0, 36) || 'read'
  let name = base
  for (let next = 2; taken.includes(name); next++) name = `${base}_${next}`
  return name
}

/** A ready one is called as the service is, numbered when another already is. */
function freeName(wanted: string, connectors: Connector[]): string {
  const taken = new Set(connectors.map((one) => one.name.toLowerCase()))
  let name = wanted
  for (let next = 2; taken.has(name.toLowerCase()); next++) name = `${wanted} ${next}`
  return name
}

export class KeyedForm {
  readonly connector: Connector | undefined
  /** Absent for a service the person describes. */
  readonly service: ReadyService | undefined
  readonly #id: string
  name = $state('')
  address = $state('')
  header = $state('')
  key = $state('')
  reads = $state<Read[]>([])
  /** The thing to read being written, when one is. */
  draft = $state<{ brings: string; path: string }>()
  wrongDraft = $state<{ brings?: string; path?: string }>({})
  wrongAddress = $state(false)
  noneOn = $state(false)
  /** What the last test gave when only a part of it worked. */
  tried = $state.raw<TriedRead[]>()
  /** Why nothing came. */
  failure = $state<Problem>()
  testing = $state(false)
  /** A test was asked, so the first steps are over. */
  looked = $state(false)
  /** What may be saved without looking again. */
  #accepted = ''
  #left = false

  constructor(connectors: Connector[], service?: ReadyService, connector?: Connector) {
    this.connector = connector
    this.service = service
    this.#id = connector?.id ?? newId()
    const kept = connector?.byKey
    this.name = connector?.name ?? (service ? freeName(service.name, connectors) : '')
    this.address = connector?.address ?? service?.address ?? ''
    this.header = kept?.header ?? service?.header ?? ''
    const names = new Set(kept?.reads.map((read) => read.name))
    this.reads = service
      ? service.reads.map((read) => ({ ...read, on: !kept || names.has(read.name) }))
      : (kept?.reads ?? []).map((read) => ({ ...read, on: true }))
    if (!service && this.reads.length === 0) this.draft = { brings: '', path: '' }
    if (connector?.error === 'refused') this.failure = 'refused'
  }

  /** The one kept is only good at the address it was typed for. */
  get needsKey(): boolean {
    return this.connector?.address !== this.address.trim()
  }

  /** Who is said to have refused or not answered. */
  get who(): string {
    const words = t.connectors.keyed
    return this.service ? words.ofReady(this.service.name) : words.ofOwn(this.name.trim())
  }

  /** How one read is called and what it brings, in the words of the person. */
  words(read: Read): [string, string] {
    const known = this.service && t.connectors.keyed.ready[this.service.key]?.reads[read.name]
    return known ? [known[0]!, known[1]!] : [read.brings, read.path]
  }

  /** What was said of the old address or key is not said of the new one. */
  changed(): void {
    for (const read of this.reads) {
      if (this.tried?.some((one) => one.name === read.name && one.problem)) read.on = true
    }
    this.tried = undefined
    this.failure = undefined
    this.wrongAddress = false
    this.#accepted = ''
  }

  /** Puts what is being written in the list. Says whether there is nothing left to write. */
  keepDraft(): boolean {
    if (!this.draft) return true
    const brings = this.draft.brings.trim()
    const written = this.draft.path.trim()
    const words = t.connectors.keyed
    // Nothing written over a list that has something is not a thing to read.
    if (!brings && !written && this.reads.length > 0) {
      this.draft = undefined
      return true
    }
    this.wrongDraft = { brings: brings ? undefined : words.needName, path: written ? undefined : words.needPath }
    if (!brings || !written) return false
    const taken = this.reads.map((read) => read.name)
    const path = written.startsWith('/') ? written : `/${written}`
    this.reads.push({ name: toolName(brings, taken), path, brings, on: true })
    this.draft = undefined
    return true
  }

  write(read?: Read): void {
    // What was already written whole is not lost to the one being changed.
    if (this.draft?.brings.trim() && this.draft.path.trim()) this.keepDraft()
    if (read) this.reads = this.reads.filter((one) => one !== read)
    this.wrongDraft = {}
    this.draft = { brings: read?.brings ?? '', path: read?.path ?? '' }
  }

  drop(read: Read): void {
    this.reads = this.reads.filter((one) => one !== read)
    if (this.reads.length === 0) this.write()
  }

  /** The step was left: what is still being asked is for nobody. */
  leave(): void {
    this.#left = true
  }

  #byKey() {
    const reads = this.reads.filter((read) => read.on).map(({ name, path, brings }) => ({ name, path, brings }))
    return { header: this.header.trim() || undefined, reads }
  }

  #signature = () => JSON.stringify([this.address.trim(), this.key, this.#byKey()])

  /** Looks first. Gives what saves it, or nothing when there is something for the person to see. */
  async save(app: App): Promise<SettingsQuestion | undefined> {
    if (!this.keepDraft()) return
    this.wrongAddress = !this.service && !/^https:\/\//i.test(this.address.trim())
    const byKey = this.#byKey()
    this.noneOn = byKey.reads.length === 0
    if (this.wrongAddress || this.noneOn) return
    const address = this.address.trim()
    const key = this.key || undefined
    const question: SettingsQuestion = { type: 'putConnector', id: this.#id, name: this.name.trim(), address, key, on: this.connector?.on ?? true, byKey }
    const asked = this.#signature()
    if (asked === this.#accepted) return question
    this.failure = undefined
    this.tried = undefined
    this.looked = true
    this.testing = true
    let tried: TriedRead[]
    try {
      tried = await app.ask({ type: 'testConnector', id: this.connector?.id, address, key, byKey })
    } finally {
      this.testing = false
    }
    // Left behind, or written over while it was looked at.
    if (this.#left || asked !== this.#signature()) return
    const bad = tried.filter((one) => one.problem)
    if (bad.length === 0) return question
    if (bad.length === tried.length) {
      this.failure = bad.some((one) => ofTheKey(one.problem)) ? 'refused' : bad[0]!.problem
      return
    }
    this.tried = tried
    for (const read of this.reads) {
      if (bad.some((one) => one.name === read.name)) read.on = false
    }
    this.#accepted = this.#signature()
  }
}
