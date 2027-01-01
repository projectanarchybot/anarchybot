/** Signing in from the app, as the made-up computer answers it. */
import type { AccountEntry, Engine, EntryQuestion, Settings } from '../protocol'

/** A code the made-up site no longer takes. */
const SPENT = 'velho'
/** How many asks until the made-up person has entered on the site of Codex. */
const ASKS = 3

const PAGES: Record<Engine, Pick<AccountEntry, 'address' | 'code'>> = {
  claude: { address: 'https://claude.ai/oauth/authorize' },
  codex: { address: 'https://auth.openai.com/codex/device', code: 'KD7F-4MQ2R' },
  // Whatever is no account is another tool.
  acp: { address: 'https://www.kimi.com/code/authorize_device', code: 'WXYZ-9K2Q' },
}

export class DemoEntries {
  #entries = new Map<string, AccountEntry>()
  #asks = 0

  answer(question: EntryQuestion, { accounts }: Settings): AccountEntry | null {
    const { id } = question
    if (question.type === 'accountStop') {
      this.#entries.delete(id)
      return null
    }
    if (question.type === 'accountEnter') {
      this.#asks = 0
      const engine = accounts.find((one) => one.id === id)?.engine ?? 'acp'
      return this.#keep({ id, engine, ...PAGES[engine], step: 'waiting' })
    }
    const entry = this.#entries.get(id)
    if (!entry) return null
    if (question.type === 'accountCode') {
      return this.#keep(question.code === SPENT ? { ...entry, step: 'failed', failure: 'expired' } : { ...entry, step: 'done' })
    }
    const entered = entry.code !== undefined && entry.step === 'waiting' && ++this.#asks >= ASKS
    // A new one each time, as what comes from a server is.
    return entered ? this.#keep({ ...entry, step: 'done' }) : { ...entry }
  }

  #keep(entry: AccountEntry): AccountEntry {
    this.#entries.set(entry.id, entry)
    return entry
  }
}
