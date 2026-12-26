import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

import { broken } from './contract.mjs'
import { channelOf, jumps, record, refusedTag, sha256, storeListOf } from './release.mjs'

const temporary = () => mkdtempSync(join(tmpdir(), 'release-'))
const release = (tagName, isDraft = false) => ({ tagName, isDraft, isPrerelease: false })
const recorded = (...versions) => versions.map(([version, date]) => ({ version, date, contract: 1 }))

test('a tag is the number of Cargo.toml, above what is published and after its record', () => {
  const before = recorded(['1.2.0', '2027-01-01'])

  assert.deepEqual(refusedTag('v1.10.0', '1.10.0', [release('v1.2.0'), release('v9.0.0', true)], before), [])
  for (const [tag, version, releases, told] of [
    ['v1.3.0', '1.4.0', [], /not v1\.4\.0/],
    ['v1.2.0', '1.2.0', [release('v1.2.0')], /not above 1\.2\.0/],
    ['v1.1.9', '1.1.9', [], /not above 1\.2\.0/],
    ['v2.0.0', '2.0.0', [release('v1.3.0')], /1\.3\.0 went out and is not in published/],
    ['v1.1000.0', '1.1000.0', [], /below 1000/],
  ]) {
    assert.match(refusedTag(tag, version, releases, before).join('\n'), told, tag)
  }
})

test('the file of a release names each package by its size and sum, for the owner to sign', () => {
  const folder = temporary()
  writeFileSync(join(folder, 'one.tar.gz'), 'abc')
  writeFileSync(join(folder, 'install-server.sh'), 'x')
  writeFileSync(join(folder, 'anarchy-bot.apk'), 'y')
  writeFileSync(join(folder, 'two.deb'), 'z')
  writeFileSync(join(folder, 'two.rpm'), 'z')
  writeFileSync(join(folder, 'NOTICES.txt'), 'not a package')

  const channel = channelOf(folder, '1.0.0', 1, '2027-01-01')

  assert.deepEqual(channel.packages.map((one) => one.name), ['anarchy-bot.apk', 'install-server.sh', 'one.tar.gz', 'two.deb', 'two.rpm'])
  assert.deepEqual(channel.packages[2], { name: 'one.tar.gz', size: 3, sha256: sha256('abc') })
  assert.deepEqual([channel.channel, channel.serial, channel.share, channel.stopped], ['stable', 0, 100, []])
  assert.deepEqual(channel.changes, { pt: [], en: [] })
})

test('the list of the store holds the table as it is, numbered when it is signed', () => {
  const table = { services: [{ key: 'one' }] }

  const list = storeListOf(table, '1.0.0')

  assert.deepEqual([list.list, list.format, list.version, list.serial], ['store', 1, '1.0.0', 0])
  assert.deepEqual([list.down, list.left, list.services], [[], [], table.services])
})

test('the record of a version keeps its line, each step of the database and the contract', () => {
  const folder = join(temporary(), 'published')

  record(folder, '1.0.0', '2027-01-01')

  assert.match(readFileSync(join(folder, 'versions'), 'utf8'), /\n1\.0\.0 2027-01-01 1\n$/)
  const lines = readFileSync(join(folder, 'migrations'), 'utf8').split('\n')
  assert.match(lines.find((line) => line.endsWith('001_start.sql')), /^[0-9a-f]{64} {2}001_start\.sql$/)
  const shape = JSON.parse(readFileSync(join(folder, 'contract-1.json'), 'utf8'))
  assert.deepEqual(broken(shape, shape), [])
})

test('updates are tried from every version, then from the ends of each year', () => {
  assert.deepEqual(jumps([]), [['main']])
  const few = recorded(['1.0.0', '2027-01-01'], ['1.1.0', '2027-02-01'], ['1.2.0', '2027-03-01'], ['1.3.0', '2027-04-01'])
  assert.deepEqual(jumps(few), [['1.0.0', '1.1.0', '1.2.0'], ['1.3.0']])

  const years = [2027, 2028].flatMap((year) => [1, 2, 3, 4, 5, 6, 7].map((month) => [`${year}.${month}.0`, `${year}-0${month}-01`]))
  assert.deepEqual(jumps(recorded(...years)), [['2027.1.0', '2027.7.0', '2028.1.0'], ['2028.7.0']])
})
