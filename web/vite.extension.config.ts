import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig, type BuildOptions, type Plugin } from 'vite'
import { SERVICE_SITE } from './service'
import { VERSION } from './version'

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)))

/** A script of the server that is one function, given to who imports it as it is written there. */
const asFunction: Plugin = {
  name: 'as-function',
  load(id) {
    if (id.endsWith('?function')) return `export default ${readFileSync(id.slice(0, -'?function'.length), 'utf8')}`
  },
}

/** What the browser reads of the extension besides its scripts, taken as it is. */
const asWritten: Plugin = {
  name: 'as-written',
  generateBundle() {
    // With a service of accounts, the panel enters by it, and reads its site here.
    const manifest = { ...JSON.parse(String(read('../extension/manifest.json'))), version: VERSION, homepage_url: SERVICE_SITE }
    this.emitFile({ type: 'asset', fileName: 'manifest.json', source: JSON.stringify(manifest, undefined, 2) })
    const files: Record<string, string> = {
      '_locales/en/messages.json': '../extension/_locales/en/messages.json',
      '_locales/pt_BR/messages.json': '../extension/_locales/pt_BR/messages.json',
      'theme.js': './public/theme.js',
      'icon-192.png': './public/icon-192.png',
      'icon-512.png': './public/icon-512.png',
    }
    for (const [fileName, path] of Object.entries(files)) this.emitFile({ type: 'asset', fileName, source: read(path) })
  },
}

/**
 * The extension of the browser, built apart from the program into `dist-extension`. What runs in a
 * page is one script with nothing to import, so it is built by itself, with `--mode page`.
 */
export default defineConfig(({ mode }) => {
  const page = mode === 'page'
  const rolldownOptions: BuildOptions['rolldownOptions'] = page
    ? { input: '../extension/page.ts', output: { format: 'iife', entryFileNames: '[name].js' } }
    : {
        input: ['panel.html', 'options.html', '../extension/background.ts'],
        // The manifest names the worker.
        output: { entryFileNames: ({ name }) => (name === 'background' ? '[name].js' : 'assets/[name]-[hash].js') },
      }
  return {
    define: { __VERSION__: JSON.stringify(VERSION) },
    plugins: [asFunction, ...(page ? [] : [svelte(), tailwindcss(), asWritten])],
    publicDir: false,
    build: {
      outDir: 'dist-extension',
      emptyOutDir: !page,
      // Of the Chrome the manifest asks for, or newer.
      target: 'chrome120',
      modulePreload: false,
      reportCompressedSize: false,
      rolldownOptions,
    },
  }
})
