import { later } from '../lib/lazy'

/** The thin lines of what happened: under an answer, and where a bot got another model. */
export const loadHappened = later(() => import('../inside/happened'))
