import { expect, test } from 'vitest'
import { tableOf } from './table'

test('a comparison becomes a table whose cells say only what is written', () => {
  const csv = '"Pousada","Site"\n"Do *Sol*, a ""melhor""","https://exemplo.test/a_b"\n'

  expect(tableOf(csv)).toBe('| Pousada | Site |\n| --- | --- |\n| Do \\*Sol\\*, a "melhor" | https://exemplo.test/a_b |')
})
