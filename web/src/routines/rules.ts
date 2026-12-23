/** What can be checked before a routine runs, the server's table, by the field each one asks. */
import type { WaitCondition } from '../lib/protocol'

export const WATCHED: Record<WaitCondition, 'task' | 'conversation' | 'file' | 'page'> = {
  item_done: 'task',
  conversation_ended: 'conversation',
  file_exists: 'file',
  file_changed: 'file',
  page_answers: 'page',
  page_changed: 'page',
}

/** Holds when what is there differs from what was there before. */
export const byChange = (when: WaitCondition): boolean => when.endsWith('_changed')
