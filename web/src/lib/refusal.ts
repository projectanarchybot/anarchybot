import { noteProblem } from './problems'
import { Refusal } from './protocol'
import { t } from './page-texts'

/** What went wrong, in words for the person, with the code to tell someone when there is one. */
export const why = (error: unknown): string => {
  noteProblem(error)
  if (!(error instanceof Refusal)) return t.refusal.server
  const said = t.refusal[error.reason]
  return error.code === undefined ? said : `${said} ${t.errorCode(error.code)}`
}
