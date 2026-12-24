import { t } from '../lib/page-texts'
import type { Approval } from '../lib/protocol'

/** The line that says why something is asked. A proof of being human says what to do, in our own words.
 * Every card of a request asks here, so that all of them say the same. */
export const reasonOf = (approval: Approval): string | undefined => (approval.proof ? t.browser.proof : approval.reason)
