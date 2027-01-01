import type { KeptQuestion } from '../lib/protocol'

/** Something kept that is about to be forgotten: what is asked of the person, and then of the server. */
export type Forgetting = { title: string; text: string; question: KeptQuestion }
