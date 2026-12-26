// The page must open fast on a phone: what it needs before showing anything has a ceiling.
import { readFileSync } from 'node:fs'
import { brotliCompressSync, gzipSync } from 'node:zlib'

const LIMIT_KB = 100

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
if (total > LIMIT_KB) process.exit(1)
