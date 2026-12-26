// What the Package workflow does for a release, apart from building it:
//   tag <tag> < releases.json   refuses a tag that is not the number of Cargo.toml, or not above the last
//   channel <folder>            writes the stable.json of the packages in the folder and the
//                               store-list.json of the services, to be signed
//   record <folder>             writes what published/ becomes once this version is out
//   jumps                       the published versions an update is tried from, a few per machine

import { createHash } from 'node:crypto'
import { appendFileSync, cpSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { VERSION } from '../../web/version.ts'
import { constant, shapeOf, versionsOf } from './contract.mjs'

const ROOT = new URL('../../', import.meta.url)
const text = (path) => readFileSync(new URL(path, ROOT), 'utf8')
const protocol = () => text('web/src/lib/protocol.ts')
const published = () => versionsOf(text('published/versions'))

export const sha256 = (content) => createHash('sha256').update(content).digest('hex')

const numbers = (version) => version.split('.').map(Number)
const above = (one, other) => {
  const [a, b] = [numbers(one), numbers(other)]
  const at = a.findIndex((number, place) => number !== b[place])
  return at >= 0 && a[at] > b[at]
}

/**
 * Why `tag` may not be published. `releases` is what GitHub has, drafts apart; `recorded` is what
 * `published/versions` has, which every release that went out has to be in.
 */
export function refusedTag(tag, version, releases, recorded) {
  const found = []
  if (tag !== `v${version}`) found.push(`the tag ${tag} is not v${version}, the number of Cargo.toml`)
  // The number of Android gives three digits to each of the last two.
  if (!/^\d+\.\d{1,3}\.\d{1,3}$/.test(version)) found.push(`${version} is not three numbers, the last two below 1000`)
  const out = releases.filter((one) => !one.isDraft && !one.isPrerelease).map((one) => one.tagName.replace(/^v/, ''))
  const known = new Set(recorded.map((one) => one.version))
  for (const one of out.filter((release) => !known.has(release))) {
    found.push(`${one} went out and is not in published/: commit the record of its run first`)
  }
  for (const one of new Set([...out, ...known])) {
    if (!above(version, one)) found.push(`${version} is not above ${one}, which is published`)
  }
  return found
}

/** The files of a release, as its `stable.json` and its sums name them. */
const packaged = (folder) => readdirSync(folder).filter((name) => /\.(tar\.gz|zip|exe|sh|ps1|apk|deb|rpm)$/.test(name)).sort()

/**
 * The file of the release before the owner signs it, with their words on what changed, the share
 * of the servers that take it and the versions stopped. Signing gives it its serial.
 */
export function channelOf(folder, version, contract, date) {
  const packages = packaged(folder).map((name) => {
    const content = readFileSync(join(folder, name))
    return { name, size: content.length, sha256: sha256(content) }
  })
  const owners = { serial: 0, share: 100, stopped: [], changes: { pt: [], en: [] } }
  return { channel: 'stable', version, contract, date, ...owners, packages }
}

/**
 * The list of the store as a file of the release, to be signed with a key of its own. Between
 * releases the owner changes it: words, the services `down` and the ones that `left`.
 */
export function storeListOf(table, version) {
  return { list: 'store', format: 1, version, serial: 0, down: [], left: [], services: table.services }
}

/** The names of the steps of the database, in the order they are taken. */
const steps = () => [...text('crates/store/src/schema.rs').matchAll(/include_str!\("\.\.\/migrations\/([^"]+)"\)/g)].map((found) => found[1])

/** Writes into `folder` what `published/` becomes when `version` is out. */
export function record(folder, version, date) {
  cpSync(new URL('published/', ROOT), folder, { recursive: true })
  const contract = constant(protocol(), 'CONTRACT')
  appendFileSync(join(folder, 'versions'), `${version} ${date} ${contract}\n`)
  const recorded = text('published/migrations').split('\n').filter((line) => line && !line.startsWith('#'))
  const added = steps()
    .slice(recorded.length)
    .map((name) => `${sha256(text(`crates/store/migrations/${name}`).replaceAll('\r\n', '\n'))}  ${name}\n`)
  appendFileSync(join(folder, 'migrations'), added.join(''))
  const shape = shapeOf((name) => text(`web/src/lib/${name}.ts`))
  writeFileSync(join(folder, `contract-${contract}.json`), `${JSON.stringify(shape, null, 1)}\n`)
}

const PER_MACHINE = 3
const ALL_UP_TO = 12

/**
 * The versions an update is tried from, in groups of one machine each: all of them while they are
 * few, then the first and the last of each year. Before the first one, the program of `main`.
 */
export function jumps(recorded) {
  if (!recorded.length) return [['main']]
  const ends = (one, at) => [recorded[at - 1], recorded[at + 1]].some((other) => other?.date.slice(0, 4) !== one.date.slice(0, 4))
  const taken = (recorded.length > ALL_UP_TO ? recorded.filter(ends) : recorded).map((one) => one.version)
  const groups = []
  for (let at = 0; at < taken.length; at += PER_MACHINE) groups.push(taken.slice(at, at + PER_MACHINE))
  return groups
}

const today = () => new Date().toISOString().slice(0, 10)

const commands = {
  tag(tag) {
    const refused = refusedTag(tag, VERSION, JSON.parse(readFileSync(0, 'utf8')), published())
    for (const why of refused) console.error(`::error::${why}`)
    process.exitCode = refused.length ? 1 : 0
  },
  channel(folder) {
    const write = (name, content) => writeFileSync(join(folder, name), `${JSON.stringify(content, null, 2)}\n`)
    write('stable.json', channelOf(folder, VERSION, constant(protocol(), 'CONTRACT'), today()))
    write('store-list.json', storeListOf(JSON.parse(text('crates/core/src/services.json')), VERSION))
  },
  record: (folder) => record(folder, VERSION, today()),
  jumps: () => console.log(JSON.stringify(jumps(published()))),
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, argument] = process.argv.slice(2)
  if (!(command in commands)) throw new Error(`what to do is one of ${Object.keys(commands).join(', ')}`)
  commands[command](argument)
}
