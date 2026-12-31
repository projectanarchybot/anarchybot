import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { brotliCompressSync } from 'node:zlib'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import type { Plugin, Rollup } from 'vite'
import { defineConfig } from 'vitest/config'
import { opening } from './src/opening/plugin.ts'
import { VERSION } from './version'

// The server sends the same rules. Tested here so that nothing on the page ever needs an exception.
const contentSecurityPolicy = readFileSync(new URL('./content-security-policy.txt', import.meta.url), 'utf8').trim()

/** Leaves a compressed copy beside every file that gains from it, so that the server never compresses. */
export const compressed: Plugin = {
  name: 'compressed',
  apply: 'build',
  writeBundle({ dir = 'dist' }) {
    for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' })) {
      if (!/\.(js|css|html|svg|webmanifest)$/.test(name)) continue
      const file = join(dir, name)
      writeFileSync(`${file}.br`, brotliCompressSync(readFileSync(file)))
    }
  },
}

/**
 * Where each mark of the store ended up, by the key of its service, for the apps of a telephone: they
 * carry none of the marks and ask the server for the ones they show (the store screens of the Android app).
 */
const marks: Plugin = {
  name: 'marks',
  apply: 'build',
  generateBundle(_, bundle) {
    const found = Object.values(bundle).flatMap((one) => {
      if (one.type !== 'asset') return []
      const from = one.originalFileNames.find((name) => name.includes('brands/store/'))
      return from ? [[from.slice(from.lastIndexOf('/') + 1, from.lastIndexOf('.')), `/${one.fileName}`]] : []
    })
    this.emitFile({ type: 'asset', fileName: 'brands/store.json', source: JSON.stringify(Object.fromEntries(found.sort())) })
  },
}

/** The service worker, told which files the program is made of. */
const worker: Plugin = {
  name: 'worker',
  apply: 'build',
  generateBundle: {
    // After everything that goes in the bundle.
    order: 'post',
    handler(_, bundle) {
      const assets = Object.keys(bundle).flatMap((name) => (name.startsWith('assets/') ? [`/${name}`] : []))
      const source = readFileSync(new URL('./sw.js', import.meta.url), 'utf8').replace('/*assets*/ []', JSON.stringify(assets))
      this.emitFile({ type: 'asset', fileName: 'sw.js', source })
    },
  },
}

/**
 * The page finds out what to load in steps: the language, then the program. Here it is told of all of it at once, so that
 * nothing waits for the step before to arrive.
 */
const together: Plugin = {
  name: 'together',
  apply: 'build',
  transformIndexHtml: {
    order: 'post',
    handler(html, { bundle = {} }) {
      const chunkOf = (module: string): Rollup.OutputChunk => {
        const found = Object.values(bundle).find((one) => one.type === 'chunk' && one.facadeModuleId?.endsWith(module))
        if (found?.type !== 'chunk') throw new Error(`no chunk for ${module}`)
        return found
      }
      const scripts = new Set<string>()
      const styles = new Set<string>()
      const add = (chunk: Rollup.OutputChunk) => {
        if (scripts.has(chunk.fileName)) return
        scripts.add(chunk.fileName)
        for (const style of chunk.viteMetadata?.importedCss ?? []) styles.add(style)
        for (const name of chunk.imports) {
          const next = bundle[name]
          if (next?.type === 'chunk') add(next)
        }
      }
      add(chunkOf('/src/start.ts'))
      const missing = (file: string) => !html.includes(`"/${file}"`)
      const link = (rel: string, file: string) => ({ tag: 'link', attrs: { rel, crossorigin: true, href: `/${file}` } })
      const words = (['pt', 'en', 'es'] as const).map((name) => `data-${name}="/${chunkOf(`/src/lib/words/${name}.ts`).fileName}"`)
      return {
        html: html.replace('src="/theme.js"', `$& ${words.join(' ')}`),
        tags: [
          ...[...scripts].filter(missing).map((file) => link('modulepreload', file)),
          ...[...styles].filter(missing).map((file) => link('stylesheet', file)),
        ],
      }
    },
  },
}

type Modules = { getModuleInfo: (id: string) => { importedIds: string[] } | null }

/** Everything a file of ours brings along without `import()`, itself included. */
function broughtBy(file: string, modules: Modules): Set<string> {
  const found = new Set([fileURLToPath(new URL(`./src/${file}`, import.meta.url))])
  // A set keeps taking what is added while it is walked.
  for (const id of found) for (const next of modules.getModuleInfo(id)?.importedIds ?? []) found.add(next)
  return found
}

/**
 * What the program needs before showing anything goes in one file, since each file of its own costs bytes, and what a
 * conversation needs besides goes in another. `start.ts` stays apart, for `together` to find it, and so does what
 * `main.ts` needs before the words are there.
 */
function gathered(): (id: string, modules: Modules) => string | null {
  let first: Set<string> | undefined
  let conversation: Set<string>
  return (id, modules) => {
    if (!first) {
      const before = broughtBy('main.ts', modules)
      const [start, ...after] = broughtBy('start.ts', modules)
      const known = new Set([...before, start, ...after])
      first = new Set(after.filter((one) => one !== start && !before.has(one)))
      conversation = new Set([...broughtBy('conversation/Conversation.svelte', modules)].filter((one) => !known.has(one)))
    }
    return first.has(id) ? 'first' : conversation.has(id) ? 'conversation' : null
  }
}

export default defineConfig({
  define: { __VERSION__: JSON.stringify(VERSION) },
  plugins: [svelte(), tailwindcss(), opening, together, marks, worker, compressed],
  build: {
    target: 'baseline-widely-available',
    reportCompressedSize: false,
    rolldownOptions: { output: { codeSplitting: { includeDependenciesRecursively: false, groups: [{ name: gathered() }] } } },
  },
  // The address of the app of the demo, added as the server adds the one of its preview.
  preview: { headers: { 'Content-Security-Policy': contentSecurityPolicy.replace("frame-src 'self'", "frame-src http://127.0.0.1:4174 'self'") } },
  test: { include: ['src/**/*.test.ts'], environment: 'node', setupFiles: './src/lib/words/for-tests.ts' },
})
