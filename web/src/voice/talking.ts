/** The finger is down, a tap asked for the words in the field, or the recording goes as it is. */
export type Talking = 'hold' | 'dictate' | 'send'

/** What was said, ready to follow what a field holds: without the full stop a sentence is given. */
export const dictated = (typed: string, said: string): string => [typed.trim(), said.replace(/[.!?…]+$/, '')].filter(Boolean).join(' ')
