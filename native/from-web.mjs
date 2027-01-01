// What the apps of a telephone take from the web, so that nothing is typed twice: the words, the colours and sizes, the
// icons, the faces of the bots and the mark.
//
// It reads into a neutral shape first (`tokens.json` and `words.json`, which any system can use) and then writes what
// one system reads, each with a writer of its own.
//
// `node native/from-web.mjs <out> [apple]` writes `<out>/neutral` and, for Android, `<out>/kotlin` and `<out>/res`;
// for the iPhone, `<out>/apple`.

import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { writeAndroid } from './kotlin.mjs'
import { readWeb } from './read-web.mjs'
import { readScenes } from './scenes.mjs'
import { writeApple } from './swift.mjs'

const [out, system] = process.argv.slice(2)
if (!out) throw new Error('usage: node native/from-web.mjs <out> [apple]')

const { words, pages, tokens, store } = await readWeb()
// The iPhone draws no background yet.
if (system !== 'apple') tokens.scenes = await readScenes(tokens.bodies.petals)
rmSync(out, { recursive: true, force: true })
mkdirSync(join(out, 'neutral'), { recursive: true })
writeFileSync(join(out, 'neutral/words.json'), JSON.stringify({ ...words, pages }, null, 1))
writeFileSync(join(out, 'neutral/tokens.json'), JSON.stringify(tokens, null, 1))
if (system === 'apple') writeApple(out, words, pages, tokens)
else writeAndroid(out, words, pages, tokens, store)
