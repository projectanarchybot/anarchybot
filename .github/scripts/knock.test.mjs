import assert from 'node:assert/strict'
import { test } from 'node:test'

import { summary, wrong } from './knock.mjs'

const service = (enters) => ({ name: 'One', address: 'https://one.example/mcp', enters })

test('an address is as expected when it answers, asks to sign in or moves within itself', () => {
  for (const [enters, answer] of [
    ['browser', { status: 200 }],
    ['browser', { status: 401 }],
    ['open', { status: 202 }],
    ['vault', { status: 301, location: '/elsewhere' }],
  ]) {
    assert.equal(wrong(service(enters), answer), undefined, `${enters} ${answer.status}`)
  }
  for (const [enters, answer, told] of [
    ['open', { status: 401 }, /answered 401/],
    ['browser', { status: 404 }, /answered 404/],
    ['browser', { status: 307, location: 'https://other.example/x' }, /sends to other\.example/],
    ['app', { status: 503 }, /answered 503/],
    ['browser', { failed: 'ENOTFOUND' }, /did not answer \(ENOTFOUND\)/],
  ]) {
    assert.match(wrong(service(enters), answer), told)
  }
})

test('the summary takes nothing of a stranger as markup', () => {
  const written = summary([[service('open'), 'sends to <a|b>.example']], 3)

  assert.match(written, /^3 addresses asked, 1 not as expected\./)
  assert.match(written, /sends to ab\.example \|/)
})
