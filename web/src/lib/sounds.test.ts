import { expect, test } from 'vitest'
import { heard, type Standing } from './sounds.svelte'

const standing = (more: Partial<Standing> = {}): Standing => ({ asks: [], done: [], busy: [], ...more })
const nobody = () => false

// Catches a sound for what was already there, or one for a bot the person muted.
test('a new request and a bot that finished are heard once, a muted bot never', () => {
  const asking = standing({ asks: [{ id: '1', bot: 'nina' }] })
  expect(heard(standing(), asking, nobody)).toBe('asks')
  expect(heard(asking, asking, nobody)).toBeUndefined()
  expect(heard(standing({ busy: ['nina'] }), standing({ done: ['nina'] }), nobody)).toBe('done')
  // One that was done already when the page came says nothing.
  expect(heard(standing({ done: ['nina'] }), standing({ done: ['nina'] }), nobody)).toBeUndefined()
  expect(heard(standing(), asking, (bot) => bot === 'nina')).toBeUndefined()
  expect(heard(standing({ busy: ['nina'] }), standing({ done: ['nina'] }), (bot) => bot === 'nina')).toBeUndefined()
})
