import { Refusal } from './protocol'
import { t } from './texts'

/** What went wrong, in words for the person. */
export const why = (error: unknown): string => t.refusal[error instanceof Refusal ? error.reason : 'server']
