/** How the meeting being noted is named where it is shown. */
import { t } from '../lib/page-texts'
import type { NotingSession } from './session.svelte'

export const notingTitle = ({ state }: NotingSession): string =>
  state === 'paused' ? t.noting.paused : state === 'finishing' ? t.noting.summing : state === 'failed' ? t.noting.menu : t.noting.listening
