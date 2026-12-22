import type { Settings } from '../lib/protocol'

/** Whether the tools may be signed in to here, or work with API keys alone. */
export const offersSignIn = ({ accounts }: Settings): boolean => accounts.some((one) => one.command !== undefined)
