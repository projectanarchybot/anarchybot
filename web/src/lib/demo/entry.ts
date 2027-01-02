/** Signing in from the app, as the made-up computer answers it. */
import { address } from './data'
import type { AccountEntry, Engine, EntryQuestion, Settings } from '../protocol'

/** A code the made-up site no longer takes. */
const SPENT = 'velho'
/** How many asks until the made-up person has entered on the site of Codex. */
const ASKS = 3

type Page = Pick<AccountEntry, 'address' | 'code' | 'takesCode' | 'codeCarried'>

/** With `?entry=refused`, Codex has signing in by code turned off. */
const REFUSED = address?.get('entry') === 'refused'

const PAGES: Record<Engine, Page> = {
  claude: { address: 'https://claude.ai/oauth/authorize', takesCode: true },
  codex: { address: 'https://auth.openai.com/codex/device', code: 'KD7F-4MQ2R' },
  // Whatever is no account is another tool.
  acp: { address: 'https://www.kimi.com/code/authorize_device?user_code=WXYZ-9K2Q', code: 'WXYZ-9K2Q', codeCarried: true },
}

/** The other tools that sign in unlike the first of them. */
const TOOL_PAGES: Record<string, Page> = {
  opencode: { address: 'https://opencode.ai/console/device', code: 'WXYZ-9K2Q' },
  antigravity: { address: 'https://accounts.google.com/o/oauth2/auth', takesCode: true },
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
      if (REFUSED && engine === 'codex') return this.#keep({ id, engine, step: 'failed', failure: 'refused', setting: 'https://chatgpt.com/#settings/Security' })
      return this.#keep({ id, engine, ...(TOOL_PAGES[id] ?? PAGES[engine]), step: 'waiting' })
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
