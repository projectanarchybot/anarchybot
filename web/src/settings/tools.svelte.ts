import { untrack } from 'svelte'
import { readyToEnter } from '../engines/signIn'
import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { AccountInfo, Installation, Settings, ToolQuestion, ToolsStatus } from '../lib/protocol'
import { ofTheTab } from '../lib/storage'
import { isCliEngine } from '../lib/texts'
import { markOf } from '../ui/brands'

/** How the other tools stand, as the last answer said. */
class Tools {
  status = $state.raw<ToolsStatus>()

  /** The installation of Claude Code or Codex that runs, or failed. They are shown with the accounts. */
  get program() {
    const installing = this.status?.installing
    return installing && isCliEngine(installing.id) ? installing : undefined
  }

  async ask(app: App, question: Exclude<ToolQuestion, { type: 'tryTool' }>): Promise<void> {
    this.status = await app.ask(question)
  }
}

export const tools = new Tools()

/** Asks the server to look at the tools again, as after a page of a maker was used or given up. */
export const lookAgain = (app: App): void => void tools.ask(app, { type: 'tools', look: true }).catch(() => {})

/** How much of the download came, of a hundred. */
export const percentOf = (one: Installation | undefined): number => (one?.total ? Math.floor((100 * one.done) / one.total) : 0)

/** How an installation of Claude Code or Codex goes, in a line. */
export function progressOf(one: Installation): string {
  if (one.failed) return t.otherTools.failed[one.failed]
  if (one.step === 'download') return t.accounts.downloading(percentOf(one))
  return one.step === 'wait' ? t.accounts.waitingBots : t.accounts.checking
}

/** How often the server is asked how an installation goes. */
const EVERY_MS = 700

/** Asks how an installation goes while one runs, and says when it ended. Called by a component as it is made. */
export function followInstall(app: App, ended?: () => void): void {
  $effect(() => {
    const installing = tools.status?.installing
    if (!installing || installing.failed) return
    // Each answer brings the next question.
    const timer = setTimeout(() => void tools.ask(app, { type: 'tools' }).then(() => !tools.status?.installing && ended?.(), () => {}), EVERY_MS)
    return () => clearTimeout(timer)
  })
}

/** The account that asked to sign in and had its program installed first. Kept through a reload of the page. */
const WAITING = 'anarchy.enterOnceInstalled'

/** Says which account to sign in once the installation that begins ends. Without one, none. */
export const enterAfterInstalling = (account?: string): void => ofTheTab.write(WAITING, account)

/** Takes whoever touched to sign in on to it, once the program is there. Called by a component as it is made. */
export function enterOnceInstalled(settings: () => Settings, enter: (account: AccountInfo) => void): void {
  $effect(() => {
    // One that failed is asked for again by hand, which says so again.
    if (tools.program?.failed) return enterAfterInstalling()
    const account = readyToEnter(settings(), ofTheTab.read(WAITING))
    if (!account) return
    enterAfterInstalling()
    untrack(() => enter(account))
  })
}

/** What stands before the name of a tool: its mark, or the drawing of one that the person added. */
export const toolLead = (id: string) => ({ icon: 'squareTerminal', tone: 'violet', mark: markOf(id) }) as const
