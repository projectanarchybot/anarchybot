// The page must open fast on a phone: what it needs before showing anything has a ceiling.
import { readdirSync, readFileSync } from 'node:fs'
import { brotliCompressSync, gzipSync } from 'node:zlib'

const LIMIT_KB = 100
/** What comes later, when its file is opened, so that opening it is not waited for. */
const LATER_KB = 60
const LATER = ['Reader', 'Slides', 'Board']

const html = readFileSync('dist/index.html', 'utf8')
const needed = [...html.matchAll(/(?:src|href)="\/(assets\/[^"]+\.(?:js|css|woff2))"/g)].map((match) => match[1])
// A person downloads the words of one language: the ceiling is for whoever has the longest.
const words = [...html.matchAll(/data-(?:pt|en|es)="\/(assets\/[^"]+)"/g)].map((match) => match[1])
if (words.length !== 3) throw new Error('the words of each language are not in dist/index.html')
const scripts = needed.filter((file) => file.endsWith('.js'))
if (scripts.length === 0) throw new Error('no script found in dist/index.html')

const gzipped = (file) => gzipSync(readFileSync(`dist/${file}`)).length / 1000

let total = Math.max(...words.map(gzipped))
console.log(`words: ${total.toFixed(1)} KB gzip`)
for (const file of new Set(needed)) {
  const gzip = gzipped(file)
  const brotli = brotliCompressSync(readFileSync(`dist/${file}`)).length / 1000
  if (file.endsWith('.js')) total += gzip
  console.log(`${file}: ${gzip.toFixed(1)} KB gzip, ${brotli.toFixed(1)} KB brotli`)
}

console.log(`initial JavaScript: ${total.toFixed(1)} KB of ${LIMIT_KB} KB`)
if (total > LIMIT_KB) process.exitCode = 1

const built = readdirSync('dist/assets')
for (const name of LATER) {
  const file = built.find((one) => one.startsWith(`${name}-`) && one.endsWith('.js'))
  if (!file) throw new Error(`${name} did not come as a file of its own`)
  const size = gzipped(`assets/${file}`)
  console.log(`opened later, ${name}: ${size.toFixed(1)} KB of ${LATER_KB} KB gzip`)
  if (size > LATER_KB) process.exitCode = 1
}
