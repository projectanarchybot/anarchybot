import type { AccountInfo, Settings } from '../lib/protocol'

/** Whether the tools may be signed in to here, or work with API keys alone. */
export const offersSignIn = ({ accounts }: Settings): boolean => accounts.some((one) => one.command !== undefined)

/** Where the tab is on the computer of the server, the first account signs in in its browser. */
export const opensThere = ({ window, chosen }: AccountInfo): boolean => window === true && chosen === true

/** The account whose sign-in waited for its program, once the program is there and opens. */
export function readyToEnter({ accounts, engines }: Settings, id: string | undefined): AccountInfo | undefined {
  const account = accounts.find((one) => one.id === id)
  if (!account || account.account || account.command === undefined) return undefined
  return engines.some((one) => one.engine === account.engine && one.installed && !one.broken) ? account : undefined
}
