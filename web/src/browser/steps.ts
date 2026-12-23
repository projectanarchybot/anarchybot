import type { TaughtStep } from '../lib/protocol'
import { t } from '../lib/page-texts'
import { bare } from './address'

/** One step that was shown, in words. */
export function stepSaid(step: TaughtStep): string {
  const said = t.browser.steps
  switch (step.do) {
    case 'open':
      return said.open(bare(step.url))
    case 'click':
      if (step.signsIn) return said.signIn
      return (step.target.role === 'link' ? said.link : said.click)(step.target.name)
    case 'type':
      return said.type(step.target.name)
    case 'choose':
      return said.choose(step.option, step.target.name)
    case 'press':
      return said.press
    case 'yours':
      return said.yours
    case 'back':
      return said.back
  }
}
