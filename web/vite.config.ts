import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync } from 'node:zlib'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import type { Plugin } from 'vite'
import { defineConfig } from 'vitest/config'

// The server sends the same rules. Tested here so that nothing on the page ever needs an exception.
const contentSecurityPolicy = readFileSync(new URL('./content-security-policy.txt', import.meta.url), 'utf8').trim()

/** Leaves a compressed copy beside every file that gains from it, so that the server never compresses. */
const compressed: Plugin = {
  name: 'compressed',
  apply: 'build',
  writeBundle({ dir = 'dist' }) {
    for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' })) {
      if (!/\.(js|css|html|svg)$/.test(name)) continue
      const file = join(dir, name)
      writeFileSync(`${file}.br`, brotliCompressSync(readFileSync(file)))
    }
  },
}

export default defineConfig({
  plugins: [svelte(), tailwindcss(), compressed],
  build: { target: 'baseline-widely-available', reportCompressedSize: false },
  // The address of the app of the demo, added as the server adds the one of its preview.
  preview: { headers: { 'Content-Security-Policy': `${contentSecurityPolicy}; frame-src http://127.0.0.1:4174` } },
  test: { include: ['src/**/*.test.ts'], environment: 'node' },
})
