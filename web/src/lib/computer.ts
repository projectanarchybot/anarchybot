import { t } from './page-texts'
import type { Settings, Workspace } from './protocol'

/** Whether this page is read on the computer of the server itself. */
export const atTheMachine = ['localhost', '127.0.0.1', '[::1]'].includes(location.hostname)

/** The computer of the server as it is spoken of here: "este computador" on it, by its name from anywhere else. */
export const computerSaid = (workspace?: Workspace) => t.computer(atTheMachine ? undefined : (workspace?.serverName ?? ''))

/** Why a program cannot be added from where the person is: `computer` is where the server is. */
export const programElsewhere = (why: Exclude<NonNullable<Settings['programs']>, 'here'>, computer: string): string =>
  why === 'away' ? t.connectors.program.away(computer) : t.connectors.program.elsewhere[why]
