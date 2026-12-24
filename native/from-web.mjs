// What the apps of a telephone take from the web, so that nothing is typed twice: the words, the colours and sizes, the
// icons, the faces of the bots and the mark.
//
// It reads into a neutral shape first (`tokens.json` and `words.json`, which any system can use) and then writes what
// Android reads. Another system adds a writer of its own beside `kotlin.mjs`.
//
// `node native/from-web.mjs <out>` writes `<out>/neutral`, `<out>/kotlin` and `<out>/res`.

import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { writeAndroid } from './kotlin.mjs'
import { readWeb } from './read-web.mjs'

const [out] = process.argv.slice(2)
if (!out) throw new Error('usage: node native/from-web.mjs <out>')

const { words, pages, tokens } = await readWeb()
rmSync(out, { recursive: true, force: true })
mkdirSync(join(out, 'neutral'), { recursive: true })
writeFileSync(join(out, 'neutral/words.json'), JSON.stringify({ ...words, pages }, null, 1))
writeFileSync(join(out, 'neutral/tokens.json'), JSON.stringify(tokens, null, 1))
writeAndroid(out, words, pages, tokens)
