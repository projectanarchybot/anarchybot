// The page must open fast on a phone: what it needs before showing anything has a ceiling.
import { readFileSync } from 'node:fs'
import { brotliCompressSync, gzipSync } from 'node:zlib'

const LIMIT_KB = 100

const html = readFileSync('dist/index.html', 'utf8')
const needed = [...html.matchAll(/(?:src|href)="\/(assets\/[^"]+\.(?:js|css|woff2))"/g)].map((match) => match[1])
const scripts = needed.filter((file) => file.endsWith('.js'))
if (scripts.length === 0) throw new Error('no script found in dist/index.html')

let total = 0
for (const file of new Set(needed)) {
  const content = readFileSync(`dist/${file}`)
  const gzip = gzipSync(content).length / 1000
  const brotli = brotliCompressSync(content).length / 1000
  if (file.endsWith('.js')) total += gzip
  console.log(`${file}: ${gzip.toFixed(1)} KB gzip, ${brotli.toFixed(1)} KB brotli`)
}

console.log(`initial JavaScript: ${total.toFixed(1)} KB of ${LIMIT_KB} KB`)
if (total > LIMIT_KB) process.exit(1)
