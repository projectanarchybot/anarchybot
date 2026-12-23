import { expect, it } from 'vitest'
import { object, sign } from './drawing'

const paths = (svg: string) => [...svg.matchAll(/ d="([^"]*)"/g)].map(([, d]) => d)

it('opens a circle, a box and a round corner', () => {
  expect(paths(sign('O10 10 4'))).toEqual(['M10 6H10A4 4 0 0 1 14 10V10A4 4 0 0 1 10 14H10A4 4 0 0 1 6 10V10A4 4 0 0 1 10 6Z'])
  expect(paths(sign('R2 3 20 10 4'))).toEqual(['M6 3H18A4 4 0 0 1 22 7V9A4 4 0 0 1 18 13H6A4 4 0 0 1 2 9V7A4 4 0 0 1 6 3Z'])
  expect(paths(sign('M0 -.5B2.5 5 5'))).toEqual(['M0 -.5A2.5 2.5 0 0 1 5 5'])
})

it('cuts the piece out of the body alone', () => {
  const [parts, body, piece, mark] = paths(object('M1 1Z', 'M2 2Z', 'M3 3Z', 'M4 4Z'))
  expect([parts, body, piece, mark]).toEqual(['M4 4Z', 'M1 1ZM2 2Z', 'M2 2Z', 'M3 3Z'])
})
