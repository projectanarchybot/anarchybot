// Knocks at each address of the store without entering anywhere: one request each, one after the
// other, and writes what does not answer as it should. It changes nothing.

import { appendFileSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const WHO = 'anarchy-bot service check (+https://github.com/projectanarchybot/anarchybot)'
const BETWEEN = 2_000
const LONGEST = 10_000

/** What a program of tools is first told, to one that may be linked in the browser or is open. */
const hello = {
  method: 'POST',
  headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream' },
  body: JSON.stringify({
    jsonrpc: '2.0',
    id: 1,
    method: 'initialize',
    params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'anarchy-bot service check', version: '1' } },
  }),
}

/** Of a service that is linked at its address; the others are only pages of the company. */
const linked = (service) => service.enters === 'browser' || service.enters === 'open'

/**
 * What is wrong with an answer, or nothing. `answer` is the status with where it sends to, or the
 * code of why there was none.
 */
export function wrong(service, answer) {
  const { status, location, failed } = answer
  if (failed) return `did not answer (${failed})`
  if (status >= 300 && status < 400) {
    const to = URL.parse(location ?? '', service.address)
    if (to && to.host === new URL(service.address).host) return
    return `sends to ${to ? to.host : 'nowhere'} (${status})`
  }
  // To be asked to sign in is how a linked account answers who has not.
  if (status < 300 || (service.enters === 'browser' && status === 401)) return
  return `answered ${status}`
}

/** A table of what was found. Nothing of it is taken as markup: it comes from strangers. */
export function summary(found, asked) {
  const plain = (text) => String(text).replace(/[^\p{L}\p{N} .:_()/-]/gu, '')
  const rows = found.map(([service, why]) => `| ${plain(service.name)} | ${plain(service.address)} | ${plain(why)} |\n`)
  const head = `${asked} addresses asked, ${found.length} not as expected.\n`
  return rows.length ? `${head}\n| Service | Address | What it did |\n|---|---|---|\n${rows.join('')}` : head
}

async function knock(service) {
  const how = linked(service) ? hello : { method: 'GET' }
  try {
    const response = await fetch(service.address, {
      ...how,
      headers: { ...how.headers, 'user-agent': WHO },
      redirect: 'manual',
      signal: AbortSignal.timeout(LONGEST),
    })
    await response.body?.cancel()
    return { status: response.status, location: response.headers.get('location') }
  } catch (error) {
    return { failed: error.cause?.code ?? error.name }
  }
}

async function main() {
  const table = JSON.parse(readFileSync(new URL('../../crates/core/src/services.json', import.meta.url), 'utf8'))
  // What runs on the person's computer is not there to be knocked at.
  const asked = table.services.filter((service) => service.enters !== 'local')
  const found = []
  for (const service of asked) {
    const why = wrong(service, await knock(service))
    if (why) found.push([service, why])
    await new Promise((done) => setTimeout(done, BETWEEN))
  }
  const written = summary(found, asked.length)
  console.log(written)
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, written)
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main()
